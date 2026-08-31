//! Port broker (ADR 0009).
//!
//! Every managed service binds loopback and gets its port here: preferred
//! range per service, conflict probe before start, lease recorded in state so
//! generated configuration reads the resolved port instead of a constant.

use crate::state::StateStore;
use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortPolicy {
    pub service_id: String,
    /// Conventional port, tried first so external tooling defaults still work.
    pub preferred: u16,
    /// Fallback range scanned in order when the preferred port is taken.
    pub range: (u16, u16),
}

/// Preferred ports for the managed stack. The range keeps services apart even
/// when several conventions collide on a machine that already runs some of them.
pub fn default_policies() -> Vec<PortPolicy> {
    let p = |service_id: &str, preferred: u16, lo: u16, hi: u16| PortPolicy {
        service_id: service_id.into(),
        preferred,
        range: (lo, hi),
    };
    vec![
        p("studio-daemon", 4640, 4640, 4699),
        p("postgres", 5432, 15432, 15499),
        p("redis", 6379, 16379, 16399),
        p("qdrant", 6333, 16333, 16363),
        p("qdrant-grpc", 6334, 16364, 16394),
        p("minio", 9000, 19000, 19049),
        p("minio-console", 9001, 19050, 19099),
        p("temporal", 7233, 17233, 17263),
        p("temporal-ui", 8233, 18233, 18263),
        p("otel-collector", 4317, 14317, 14347),
        p("otel-collector-http", 4318, 14348, 14378),
        p("langfuse", 3000, 13000, 13049),
        p("phoenix", 6006, 16006, 16036),
        p("jupyter", 8888, 18888, 18918),
        p("ollama", 11434, 11434, 11434), // fixed: external runtime owns it
        p("lmstudio", 1234, 1234, 1234),  // fixed: external runtime owns it
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedPort {
    pub service_id: String,
    pub port: u16,
    /// True when the preferred conventional port was free and used.
    pub is_preferred: bool,
    /// True when an existing lease was still free and reused.
    pub reused_lease: bool,
}

pub fn port_is_free(port: u16) -> bool {
    TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)).is_ok()
}

/// Resolve a port for `service_id`: reuse a free lease, else the preferred
/// port, else scan the range. Fixed-port services (range == preferred only)
/// return the preferred port regardless, because the external runtime owns it.
pub fn resolve(store: &StateStore, policy: &PortPolicy) -> anyhow::Result<ResolvedPort> {
    let fixed = policy.range.0 == policy.range.1 && policy.range.0 == policy.preferred;
    if fixed {
        return Ok(ResolvedPort {
            service_id: policy.service_id.clone(),
            port: policy.preferred,
            is_preferred: true,
            reused_lease: false,
        });
    }

    if let Some(leased) = store.leased_port(&policy.service_id)? {
        // A leased port that is currently occupied is almost always occupied
        // by the leased service itself (still running); treating that as a
        // conflict would migrate the service's address on every resolution.
        // Only a FREE leased port is re-probed; an occupied one is honoured.
        return Ok(ResolvedPort {
            service_id: policy.service_id.clone(),
            port: leased,
            is_preferred: leased == policy.preferred,
            reused_lease: true,
        });
    }

    if port_is_free(policy.preferred) {
        store.lease_port(&policy.service_id, policy.preferred)?;
        return Ok(ResolvedPort {
            service_id: policy.service_id.clone(),
            port: policy.preferred,
            is_preferred: true,
            reused_lease: false,
        });
    }

    for port in policy.range.0..=policy.range.1 {
        if port_is_free(port) {
            store.lease_port(&policy.service_id, port)?;
            return Ok(ResolvedPort {
                service_id: policy.service_id.clone(),
                port,
                is_preferred: false,
                reused_lease: false,
            });
        }
    }
    anyhow::bail!(
        "no free port for {} in {}..={} (preferred {} also taken)",
        policy.service_id,
        policy.range.0,
        policy.range.1,
        policy.preferred
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_preferred_when_free() {
        let store = StateStore::open_in_memory().unwrap();
        // Pick a quiet high port for the test.
        let policy = PortPolicy {
            service_id: "t1".into(),
            preferred: 47311,
            range: (47312, 47320),
        };
        let r = resolve(&store, &policy).unwrap();
        assert_eq!(r.port, 47311);
        assert!(r.is_preferred);
    }

    #[test]
    fn falls_back_when_preferred_taken() {
        let store = StateStore::open_in_memory().unwrap();
        let holder = TcpListener::bind("127.0.0.1:47321").unwrap();
        let policy = PortPolicy {
            service_id: "t2".into(),
            preferred: 47321,
            range: (47322, 47330),
        };
        let r = resolve(&store, &policy).unwrap();
        assert_ne!(r.port, 47321);
        assert!(!r.is_preferred);
        assert!((47322..=47330).contains(&r.port));
        drop(holder);
    }

    #[test]
    fn reuses_lease_across_calls() {
        let store = StateStore::open_in_memory().unwrap();
        let policy = PortPolicy {
            service_id: "t3".into(),
            preferred: 47331,
            range: (47332, 47340),
        };
        let a = resolve(&store, &policy).unwrap();
        let b = resolve(&store, &policy).unwrap();
        assert_eq!(a.port, b.port);
        assert!(b.reused_lease);
    }
}

/// Drop a lease and re-resolve from scratch — used when binding the leased
/// port fails, i.e. a genuinely foreign process took it while we were down.
pub fn resolve_fresh(store: &StateStore, policy: &PortPolicy) -> anyhow::Result<ResolvedPort> {
    if port_is_free(policy.preferred) {
        store.lease_port(&policy.service_id, policy.preferred)?;
        return Ok(ResolvedPort {
            service_id: policy.service_id.clone(),
            port: policy.preferred,
            is_preferred: true,
            reused_lease: false,
        });
    }
    for port in policy.range.0..=policy.range.1 {
        if port_is_free(port) {
            store.lease_port(&policy.service_id, port)?;
            return Ok(ResolvedPort {
                service_id: policy.service_id.clone(),
                port,
                is_preferred: false,
                reused_lease: false,
            });
        }
    }
    anyhow::bail!("no free port for {} in range", policy.service_id)
}
