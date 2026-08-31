//! Secret storage. On macOS this is the login Keychain via `/usr/bin/security`.
//! Secrets never touch SQLite, logs or exported archives; callers receive a
//! [`Redacted`] wrapper whose Debug/Display output is masked.

use serde::Serialize;

/// A secret value that cannot be accidentally logged.
#[derive(Clone)]
pub struct Redacted(pub String);

impl std::fmt::Debug for Redacted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Redacted(********)")
    }
}
impl std::fmt::Display for Redacted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("********")
    }
}
impl Serialize for Redacted {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str("********")
    }
}

pub trait SecretStore: Send + Sync {
    fn set(&self, service: &str, account: &str, value: &Redacted) -> crate::Result<()>;
    fn get(&self, service: &str, account: &str) -> crate::Result<Option<Redacted>>;
    fn delete(&self, service: &str, account: &str) -> crate::Result<()>;
}
