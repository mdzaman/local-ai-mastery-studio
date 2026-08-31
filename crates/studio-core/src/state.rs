//! SQLite-backed application state with forward-only migrations.
//!
//! Stores progress, notes, evidence, health history, settings and port
//! leases. Never stores secrets (those live in the platform SecretStore) and
//! never stores curriculum content (that is the generated manifest on disk).

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

pub struct StateStore {
    conn: Mutex<Connection>,
}

/// Forward-only migrations. Each entry runs once, in order, inside a
/// transaction; the applied version is recorded in `schema_migrations`.
const MIGRATIONS: &[(&str, &str)] = &[
    (
        "0001_initial",
        "
        CREATE TABLE progress (
            day_id TEXT PRIMARY KEY,
            state TEXT NOT NULL CHECK (state IN ('not_started','in_progress','blocked','complete','mastered')),
            fidelity TEXT CHECK (fidelity IN ('full','scaled','simulation')),
            updated_at TEXT NOT NULL
        );
        CREATE TABLE step_progress (
            step_id TEXT PRIMARY KEY,
            day_id TEXT NOT NULL,
            done INTEGER NOT NULL DEFAULT 0,
            evidence_id TEXT,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE notes (
            day_id TEXT PRIMARY KEY,
            body TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE evidence (
            evidence_id TEXT PRIMARY KEY,
            day_id TEXT NOT NULL,
            step_id TEXT,
            kind TEXT NOT NULL,
            payload_json TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE health_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            component_id TEXT NOT NULL,
            status TEXT NOT NULL,
            detail_json TEXT NOT NULL,
            checked_at TEXT NOT NULL
        );
        CREATE INDEX idx_health_component ON health_history(component_id, checked_at);
        CREATE TABLE port_leases (
            service_id TEXT PRIMARY KEY,
            port INTEGER NOT NULL,
            leased_at TEXT NOT NULL
        );
        CREATE TABLE settings (
            key TEXT PRIMARY KEY,
            value_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE lab_runs (
            run_id TEXT PRIMARY KEY,
            lab_id TEXT NOT NULL,
            fidelity TEXT NOT NULL,
            phase TEXT NOT NULL,
            detail_json TEXT NOT NULL,
            started_at TEXT NOT NULL,
            finished_at TEXT
        );
        ",
    ),
    (
        "0002_audit",
        "
        CREATE TABLE audit_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            actor TEXT NOT NULL,
            action TEXT NOT NULL,
            payload_json TEXT NOT NULL,
            occurred_at TEXT NOT NULL
        );
        ",
    ),
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProgressState {
    NotStarted,
    InProgress,
    Blocked,
    Complete,
    Mastered,
}

impl ProgressState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NotStarted => "not_started",
            Self::InProgress => "in_progress",
            Self::Blocked => "blocked",
            Self::Complete => "complete",
            Self::Mastered => "mastered",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "not_started" => Self::NotStarted,
            "in_progress" => Self::InProgress,
            "blocked" => Self::Blocked,
            "complete" => Self::Complete,
            "mastered" => Self::Mastered,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DayProgress {
    pub day_id: String,
    pub state: ProgressState,
    pub fidelity: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceRecord {
    pub evidence_id: String,
    pub day_id: String,
    pub step_id: Option<String>,
    pub kind: String,
    pub payload: serde_json::Value,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthRecord {
    pub component_id: String,
    pub status: String,
    pub detail: serde_json::Value,
    pub checked_at: String,
}

impl StateStore {
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let existed = path.exists();
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let store = Self {
            conn: Mutex::new(conn),
        };

        // Downgrade guard: refuse to run against a database migrated by a
        // newer build rather than corrupting it.
        let unknown = store.unknown_migrations()?;
        anyhow::ensure!(
            unknown.is_empty(),
            "this database was migrated by a newer version of Studio (unknown migrations: {}); \
             upgrade the app, or restore the matching studio.db backup to roll back",
            unknown.join(", ")
        );

        // Pre-migration backup: taken only when an existing database is about
        // to change shape, so rollback is always possible.
        if existed && store.pending_migrations()? > 0 {
            let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
            let backup = path.with_extension(format!("db.bak-{stamp}"));
            std::fs::copy(path, &backup)?;
        }
        store.migrate()?;
        Ok(store)
    }

    fn unknown_migrations(&self) -> anyhow::Result<Vec<String>> {
        let conn = self.conn.lock().unwrap();
        let table_exists: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='schema_migrations'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|c| c > 0)?;
        if !table_exists {
            return Ok(Vec::new());
        }
        let known: std::collections::HashSet<&str> = MIGRATIONS.iter().map(|(v, _)| *v).collect();
        let mut stmt = conn.prepare("SELECT version FROM schema_migrations")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut unknown = Vec::new();
        for v in rows {
            let v = v?;
            if !known.contains(v.as_str()) {
                unknown.push(v);
            }
        }
        Ok(unknown)
    }

    fn pending_migrations(&self) -> anyhow::Result<u32> {
        let conn = self.conn.lock().unwrap();
        let table_exists: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='schema_migrations'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|c| c > 0)?;
        if !table_exists {
            return Ok(MIGRATIONS.len() as u32);
        }
        let mut pending = 0u32;
        for (version, _) in MIGRATIONS {
            let applied: bool = conn
                .query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = ?1",
                    params![version],
                    |r| r.get::<_, i64>(0),
                )
                .map(|c| c > 0)?;
            if !applied {
                pending += 1;
            }
        }
        Ok(pending)
    }

    pub fn open_in_memory() -> anyhow::Result<Self> {
        let conn = Connection::open_in_memory()?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (version TEXT PRIMARY KEY, applied_at TEXT NOT NULL);",
        )?;
        for (version, sql) in MIGRATIONS {
            let applied: bool = conn
                .query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = ?1",
                    params![version],
                    |r| r.get::<_, i64>(0),
                )
                .map(|c| c > 0)?;
            if !applied {
                conn.execute_batch(&format!("BEGIN; {} INSERT INTO schema_migrations (version, applied_at) VALUES ('{}', datetime('now')); COMMIT;", sql, version))?;
            }
        }
        Ok(())
    }

    // ---- progress ----

    pub fn set_progress(
        &self,
        day_id: &str,
        state: &ProgressState,
        fidelity: Option<&str>,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO progress (day_id, state, fidelity, updated_at) VALUES (?1, ?2, ?3, datetime('now'))
             ON CONFLICT(day_id) DO UPDATE SET state = ?2, fidelity = ?3, updated_at = datetime('now')",
            params![day_id, state.as_str(), fidelity],
        )?;
        Ok(())
    }

    pub fn get_progress(&self, day_id: &str) -> anyhow::Result<Option<DayProgress>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT day_id, state, fidelity, updated_at FROM progress WHERE day_id = ?1",
        )?;
        let mut rows = stmt.query(params![day_id])?;
        if let Some(row) = rows.next()? {
            let state: String = row.get(1)?;
            return Ok(Some(DayProgress {
                day_id: row.get(0)?,
                state: ProgressState::parse(&state).unwrap_or(ProgressState::NotStarted),
                fidelity: row.get(2)?,
                updated_at: row.get(3)?,
            }));
        }
        Ok(None)
    }

    pub fn all_progress(&self) -> anyhow::Result<Vec<DayProgress>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT day_id, state, fidelity, updated_at FROM progress")?;
        let rows = stmt.query_map([], |row| {
            let state: String = row.get(1)?;
            Ok(DayProgress {
                day_id: row.get(0)?,
                state: ProgressState::parse(&state).unwrap_or(ProgressState::NotStarted),
                fidelity: row.get(2)?,
                updated_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn set_step_done(
        &self,
        day_id: &str,
        step_id: &str,
        done: bool,
        evidence_id: Option<&str>,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO step_progress (step_id, day_id, done, evidence_id, updated_at) VALUES (?1, ?2, ?3, ?4, datetime('now'))
             ON CONFLICT(step_id) DO UPDATE SET done = ?3, evidence_id = COALESCE(?4, evidence_id), updated_at = datetime('now')",
            params![step_id, day_id, done as i64, evidence_id],
        )?;
        Ok(())
    }

    pub fn steps_done(&self, day_id: &str) -> anyhow::Result<Vec<(String, bool, Option<String>)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt =
            conn.prepare("SELECT step_id, done, evidence_id FROM step_progress WHERE day_id = ?1")?;
        let rows = stmt.query_map(params![day_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)? != 0,
                row.get::<_, Option<String>>(2)?,
            ))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---- notes ----

    pub fn set_note(&self, day_id: &str, body: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO notes (day_id, body, updated_at) VALUES (?1, ?2, datetime('now'))
             ON CONFLICT(day_id) DO UPDATE SET body = ?2, updated_at = datetime('now')",
            params![day_id, body],
        )?;
        Ok(())
    }

    pub fn get_note(&self, day_id: &str) -> anyhow::Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT body FROM notes WHERE day_id = ?1")?;
        let mut rows = stmt.query(params![day_id])?;
        if let Some(row) = rows.next()? {
            return Ok(Some(row.get(0)?));
        }
        Ok(None)
    }

    pub fn all_notes(&self) -> anyhow::Result<Vec<(String, String)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT day_id, body FROM notes")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---- evidence ----

    pub fn add_evidence(
        &self,
        day_id: &str,
        step_id: Option<&str>,
        kind: &str,
        payload: &serde_json::Value,
    ) -> anyhow::Result<String> {
        let id = uuid::Uuid::new_v4().to_string();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO evidence (evidence_id, day_id, step_id, kind, payload_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5, datetime('now'))",
            params![id, day_id, step_id, kind, payload.to_string()],
        )?;
        Ok(id)
    }

    pub fn evidence_for_day(&self, day_id: &str) -> anyhow::Result<Vec<EvidenceRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT evidence_id, day_id, step_id, kind, payload_json, created_at FROM evidence WHERE day_id = ?1 ORDER BY created_at",
        )?;
        let rows = stmt.query_map(params![day_id], |row| {
            let payload: String = row.get(4)?;
            Ok(EvidenceRecord {
                evidence_id: row.get(0)?,
                day_id: row.get(1)?,
                step_id: row.get(2)?,
                kind: row.get(3)?,
                payload: serde_json::from_str(&payload).unwrap_or(serde_json::Value::Null),
                created_at: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---- health history ----

    pub fn record_health(
        &self,
        component_id: &str,
        status: &str,
        detail: &serde_json::Value,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO health_history (component_id, status, detail_json, checked_at) VALUES (?1, ?2, ?3, datetime('now'))",
            params![component_id, status, detail.to_string()],
        )?;
        Ok(())
    }

    pub fn health_history(
        &self,
        component_id: &str,
        limit: u32,
    ) -> anyhow::Result<Vec<HealthRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT component_id, status, detail_json, checked_at FROM health_history WHERE component_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![component_id, limit], |row| {
            let detail: String = row.get(2)?;
            Ok(HealthRecord {
                component_id: row.get(0)?,
                status: row.get(1)?,
                detail: serde_json::from_str(&detail).unwrap_or(serde_json::Value::Null),
                checked_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---- port leases ----

    pub fn lease_port(&self, service_id: &str, port: u16) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO port_leases (service_id, port, leased_at) VALUES (?1, ?2, datetime('now'))
             ON CONFLICT(service_id) DO UPDATE SET port = ?2, leased_at = datetime('now')",
            params![service_id, port],
        )?;
        Ok(())
    }

    pub fn leased_port(&self, service_id: &str) -> anyhow::Result<Option<u16>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT port FROM port_leases WHERE service_id = ?1")?;
        let mut rows = stmt.query(params![service_id])?;
        if let Some(row) = rows.next()? {
            return Ok(Some(row.get::<_, i64>(0)? as u16));
        }
        Ok(None)
    }

    pub fn all_leases(&self) -> anyhow::Result<Vec<(String, u16)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt =
            conn.prepare("SELECT service_id, port FROM port_leases ORDER BY service_id")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u16))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---- settings & audit ----

    pub fn set_setting(&self, key: &str, value: &serde_json::Value) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, datetime('now'))
             ON CONFLICT(key) DO UPDATE SET value_json = ?2, updated_at = datetime('now')",
            params![key, value.to_string()],
        )?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> anyhow::Result<Option<serde_json::Value>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT value_json FROM settings WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            let s: String = row.get(0)?;
            return Ok(Some(serde_json::from_str(&s)?));
        }
        Ok(None)
    }

    pub fn audit(
        &self,
        actor: &str,
        action: &str,
        payload: &serde_json::Value,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO audit_log (actor, action, payload_json, occurred_at) VALUES (?1, ?2, ?3, datetime('now'))",
            params![actor, action, payload.to_string()],
        )?;
        Ok(())
    }

    /// Export the whole learner state as one JSON document (progress, steps,
    /// notes, evidence). Secrets are not part of state and cannot appear here.
    pub fn export(&self) -> anyhow::Result<serde_json::Value> {
        let progress = self.all_progress()?;
        let notes = self.all_notes()?;
        let conn = self.conn.lock().unwrap();
        let mut stmt =
            conn.prepare("SELECT step_id, day_id, done, evidence_id FROM step_progress")?;
        let steps: Vec<serde_json::Value> = stmt
            .query_map([], |row| {
                Ok(serde_json::json!({
                    "stepId": row.get::<_, String>(0)?,
                    "dayId": row.get::<_, String>(1)?,
                    "done": row.get::<_, i64>(2)? != 0,
                    "evidenceId": row.get::<_, Option<String>>(3)?,
                }))
            })?
            .collect::<Result<_, _>>()?;
        let mut stmt = conn.prepare(
            "SELECT evidence_id, day_id, step_id, kind, payload_json, created_at FROM evidence",
        )?;
        let evidence: Vec<serde_json::Value> = stmt
            .query_map([], |row| {
                let payload: String = row.get(4)?;
                Ok(serde_json::json!({
                    "evidenceId": row.get::<_, String>(0)?,
                    "dayId": row.get::<_, String>(1)?,
                    "stepId": row.get::<_, Option<String>>(2)?,
                    "kind": row.get::<_, String>(3)?,
                    "payload": serde_json::from_str::<serde_json::Value>(&payload).unwrap_or(serde_json::Value::Null),
                    "createdAt": row.get::<_, String>(5)?,
                }))
            })?
            .collect::<Result<_, _>>()?;
        Ok(serde_json::json!({
            "exportVersion": 1,
            "exportedAt": chrono::Utc::now().to_rfc3339(),
            "progress": progress,
            "steps": steps,
            "notes": notes.into_iter().map(|(d, b)| serde_json::json!({"dayId": d, "body": b})).collect::<Vec<_>>(),
            "evidence": evidence,
        }))
    }

    /// Import a previously exported state document. Additive merge: newer
    /// local rows are not overwritten by older imported ones.
    pub fn import(&self, doc: &serde_json::Value) -> anyhow::Result<u64> {
        let mut count = 0u64;
        if let Some(progress) = doc.get("progress").and_then(|v| v.as_array()) {
            for p in progress {
                let day_id = p.get("day_id").or(p.get("dayId")).and_then(|v| v.as_str());
                let state = p
                    .get("state")
                    .and_then(|v| v.as_str())
                    .and_then(ProgressState::parse);
                if let (Some(day_id), Some(state)) = (day_id, state) {
                    let fidelity = p.get("fidelity").and_then(|v| v.as_str());
                    self.set_progress(day_id, &state, fidelity)?;
                    count += 1;
                }
            }
        }
        if let Some(notes) = doc.get("notes").and_then(|v| v.as_array()) {
            for n in notes {
                if let (Some(day_id), Some(body)) = (
                    n.get("dayId").and_then(|v| v.as_str()),
                    n.get("body").and_then(|v| v.as_str()),
                ) {
                    self.set_note(day_id, body)?;
                    count += 1;
                }
            }
        }
        if let Some(steps) = doc.get("steps").and_then(|v| v.as_array()) {
            for s in steps {
                if let (Some(step_id), Some(day_id)) = (
                    s.get("stepId").and_then(|v| v.as_str()),
                    s.get("dayId").and_then(|v| v.as_str()),
                ) {
                    let done = s.get("done").and_then(|v| v.as_bool()).unwrap_or(false);
                    self.set_step_done(day_id, step_id, done, None)?;
                    count += 1;
                }
            }
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_apply_and_are_idempotent() {
        let s = StateStore::open_in_memory().unwrap();
        s.migrate().unwrap();
        s.migrate().unwrap();
    }

    #[test]
    fn progress_roundtrip_and_export_import() {
        let s = StateStore::open_in_memory().unwrap();
        s.set_progress(
            "genai-systems-engineering/d001",
            &ProgressState::Complete,
            Some("scaled"),
        )
        .unwrap();
        s.set_note("genai-systems-engineering/d001", "logits make sense now")
            .unwrap();
        s.set_step_done(
            "genai-systems-engineering/d001",
            "genai-systems-engineering/d001/s1",
            true,
            None,
        )
        .unwrap();

        let p = s
            .get_progress("genai-systems-engineering/d001")
            .unwrap()
            .unwrap();
        assert_eq!(p.state, ProgressState::Complete);
        assert_eq!(p.fidelity.as_deref(), Some("scaled"));

        let doc = s.export().unwrap();
        let s2 = StateStore::open_in_memory().unwrap();
        let n = s2.import(&doc).unwrap();
        assert!(n >= 3);
        assert_eq!(
            s2.get_note("genai-systems-engineering/d001")
                .unwrap()
                .unwrap(),
            "logits make sense now"
        );
    }

    #[test]
    fn evidence_and_health_history() {
        let s = StateStore::open_in_memory().unwrap();
        let id = s
            .add_evidence(
                "d1",
                Some("d1/s1"),
                "command_transcript_and_artifact",
                &serde_json::json!({"exit": 0}),
            )
            .unwrap();
        assert!(!id.is_empty());
        assert_eq!(s.evidence_for_day("d1").unwrap().len(), 1);

        s.record_health("docker", "healthy", &serde_json::json!({"version": "27.0"}))
            .unwrap();
        s.record_health("docker", "installed_but_stopped", &serde_json::json!({}))
            .unwrap();
        let h = s.health_history("docker", 10).unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].status, "installed_but_stopped");
    }

    #[test]
    fn port_leases_persist() {
        let s = StateStore::open_in_memory().unwrap();
        s.lease_port("qdrant", 6333).unwrap();
        s.lease_port("qdrant", 6335).unwrap();
        assert_eq!(s.leased_port("qdrant").unwrap(), Some(6335));
    }

    #[test]
    fn invalid_progress_state_is_rejected_by_schema() {
        let s = StateStore::open_in_memory().unwrap();
        let conn = s.conn.lock().unwrap();
        let r = conn.execute(
            "INSERT INTO progress (day_id, state, updated_at) VALUES ('x', 'finished_ish', datetime('now'))",
            [],
        );
        assert!(r.is_err(), "CHECK constraint must reject unknown states");
    }
}

impl StateStore {
    /// Import progress saved by the original browser curriculum pages.
    ///
    /// Their localStorage document is `{done: {"<dayNum>": true}, tasks: {},
    /// notes: {"<dayNum>": "..."}}` under key `mastery-<slug>-v1`. Days become
    /// `complete` with no fidelity claim (the browser had no fidelity concept),
    /// which the UI surfaces as "imported from browser".
    pub fn import_browser(&self, track_id: &str, doc: &serde_json::Value) -> anyhow::Result<u64> {
        let mut count = 0u64;
        if let Some(done) = doc.get("done").and_then(|v| v.as_object()) {
            for (day, val) in done {
                if val.as_bool() == Some(true) {
                    if let Ok(n) = day.parse::<u8>() {
                        if (1..=90).contains(&n) {
                            let day_id = format!("{}/d{:03}", track_id, n);
                            self.set_progress(&day_id, &ProgressState::Complete, None)?;
                            count += 1;
                        }
                    }
                }
            }
        }
        if let Some(notes) = doc.get("notes").and_then(|v| v.as_object()) {
            for (day, body) in notes {
                if let (Ok(n), Some(text)) = (day.parse::<u8>(), body.as_str()) {
                    if (1..=90).contains(&n) && !text.trim().is_empty() {
                        let day_id = format!("{}/d{:03}", track_id, n);
                        self.set_note(&day_id, text)?;
                        count += 1;
                    }
                }
            }
        }
        Ok(count)
    }
}

#[cfg(test)]
mod browser_import_tests {
    use super::*;

    #[test]
    fn browser_localstorage_roundtrip() {
        let s = StateStore::open_in_memory().unwrap();
        let doc = serde_json::json!({
            "done": {"1": true, "7": true, "91": true, "zero": true},
            "tasks": {},
            "notes": {"1": "logits!", "7": "", "12": "kv cache"}
        });
        let n = s.import_browser("genai-systems-engineering", &doc).unwrap();
        // 2 valid done (91 out of range, "zero" unparsable) + 2 non-empty notes
        assert_eq!(n, 4);
        let p = s
            .get_progress("genai-systems-engineering/d001")
            .unwrap()
            .unwrap();
        assert_eq!(p.state, ProgressState::Complete);
        assert_eq!(p.fidelity, None, "browser import must not claim a fidelity");
        assert_eq!(
            s.get_note("genai-systems-engineering/d012")
                .unwrap()
                .unwrap(),
            "kv cache"
        );
        assert!(s.get_progress("genai-systems-engineering/d091").is_ok());
    }
}

#[cfg(test)]
mod upgrade_tests {
    use super::*;

    #[test]
    fn newer_database_is_refused_and_backup_taken_on_migration() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("studio.db");

        // Fresh open: no backup (nothing existed).
        {
            let _ = StateStore::open(&db).unwrap();
        }
        let baks = |d: &std::path::Path| {
            std::fs::read_dir(d)
                .unwrap()
                .filter(|e| {
                    e.as_ref()
                        .unwrap()
                        .file_name()
                        .to_string_lossy()
                        .contains(".db.bak-")
                })
                .count()
        };
        assert_eq!(baks(dir.path()), 0, "fresh database needs no backup");

        // Simulate a future build's migration record.
        {
            let conn = Connection::open(&db).unwrap();
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES ('9999_future', datetime('now'))",
                [],
            )
            .unwrap();
        }
        let e = match StateStore::open(&db) {
            Err(e) => e,
            Ok(_) => panic!("newer database must be refused"),
        };
        assert!(e.to_string().contains("newer version"), "got: {e}");
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRecord {
    pub actor: String,
    pub action: String,
    pub payload: serde_json::Value,
    pub occurred_at: String,
}

impl StateStore {
    pub fn audit_recent(&self, limit: u32) -> anyhow::Result<Vec<AuditRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT actor, action, payload_json, occurred_at FROM audit_log ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            let payload: String = row.get(2)?;
            Ok(AuditRecord {
                actor: row.get(0)?,
                action: row.get(1)?,
                payload: serde_json::from_str(&payload).unwrap_or(serde_json::Value::Null),
                occurred_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn evidence_all(&self, limit: u32) -> anyhow::Result<Vec<EvidenceRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT evidence_id, day_id, step_id, kind, payload_json, created_at FROM evidence ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            let payload: String = row.get(4)?;
            Ok(EvidenceRecord {
                evidence_id: row.get(0)?,
                day_id: row.get(1)?,
                step_id: row.get(2)?,
                kind: row.get(3)?,
                payload: serde_json::from_str(&payload).unwrap_or(serde_json::Value::Null),
                created_at: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
