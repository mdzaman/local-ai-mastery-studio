//! The only process-execution primitive in the codebase (ADR 0002).
//!
//! Commands are argv arrays against an absolute, allowlisted binary. There is
//! no shell interpolation anywhere: a `&&`, `|` or `$(...)` in an argument is
//! data, never syntax. Every invocation captures a transcript for evidence.

use serde::{Deserialize, Serialize};
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandSpec {
    /// Absolute path to the binary. Relative paths are refused at run time.
    pub program: String,
    pub args: Vec<String>,
    /// Working directory; must already exist.
    pub cwd: Option<String>,
    /// Extra environment variables. The parent environment is NOT inherited
    /// wholesale; only PATH, HOME and these keys are passed through.
    pub env: Vec<(String, String)>,
    pub timeout_secs: u64,
}

impl CommandSpec {
    pub fn new(program: impl Into<String>, args: &[&str]) -> Self {
        Self {
            program: program.into(),
            args: args.iter().map(|s| s.to_string()).collect(),
            cwd: None,
            env: Vec::new(),
            timeout_secs: 60,
        }
    }

    /// Human-readable preview shown in the UI before execution.
    pub fn preview(&self) -> String {
        let mut parts = vec![self.program.clone()];
        for a in &self.args {
            if a.chars().any(|c| c.is_whitespace() || c == '"') {
                parts.push(format!("{:?}", a));
            } else {
                parts.push(a.clone());
            }
        }
        parts.join(" ")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandTranscript {
    pub spec: CommandSpec,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u128,
    pub timed_out: bool,
    pub started_at: chrono::DateTime<chrono::Utc>,
}

impl CommandTranscript {
    pub fn success(&self) -> bool {
        !self.timed_out && self.exit_code == Some(0)
    }
}

/// Run a command spec. `program` must be absolute and executable.
pub fn run(spec: &CommandSpec) -> crate::Result<CommandTranscript> {
    let path = std::path::Path::new(&spec.program);
    if !path.is_absolute() {
        return Err(crate::PlatformError::Probe(format!(
            "refusing relative program path {:?}; resolve through the binary allowlist first",
            spec.program
        )));
    }
    if !path.exists() {
        return Err(crate::PlatformError::Probe(format!(
            "program not found: {}",
            spec.program
        )));
    }

    let started_at = chrono::Utc::now();
    let started = Instant::now();

    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args);
    cmd.env_clear();
    for key in ["PATH", "HOME", "USER", "TMPDIR"] {
        if let Ok(v) = std::env::var(key) {
            cmd.env(key, v);
        }
    }
    for (k, v) in &spec.env {
        cmd.env(k, v);
    }
    if let Some(cwd) = &spec.cwd {
        cmd.current_dir(cwd);
    }
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd.spawn()?;
    let timeout = Duration::from_secs(spec.timeout_secs);
    let mut timed_out = false;

    // Poll for completion with a hard timeout; kill on expiry.
    loop {
        match child.try_wait()? {
            Some(_) => break,
            None => {
                if started.elapsed() > timeout {
                    let _ = child.kill();
                    timed_out = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    }
    let output = child.wait_with_output()?;

    Ok(CommandTranscript {
        spec: spec.clone(),
        exit_code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        duration_ms: started.elapsed().as_millis(),
        timed_out,
        started_at,
    })
}

/// Resolve a binary name against an explicit allowlist of absolute locations.
/// Returns the first existing candidate. This is the only place a bare name
/// becomes a path.
pub fn resolve_binary(name: &str, candidates: &[&str]) -> Option<String> {
    for c in candidates {
        if std::path::Path::new(c).exists() {
            return Some(c.to_string());
        }
    }
    // Fall back to PATH lookup for well-known names, still returning absolute.
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in path_var.split(':') {
            let p = std::path::Path::new(dir).join(name);
            if p.exists() {
                return Some(p.to_string_lossy().into_owned());
            }
        }
    }
    None
}
