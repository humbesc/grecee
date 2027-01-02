//! Secret storage types (design 7.1). Type surface only: no keyring, no I/O.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A `#[persist(secret)]` field of a store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecretField {
    pub name: &'static str,
    /// True when the field type is `Option<String>`.
    pub optional: bool,
}

#[derive(Debug)]
pub enum SecretError {
    /// No keyring on this machine or session.
    Unavailable(String),
    Other(String),
}

impl std::fmt::Display for SecretError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(reason) => write!(formatter, "secret store unavailable: {reason}"),
            Self::Other(reason) => write!(formatter, "secret store error: {reason}"),
        }
    }
}

impl std::error::Error for SecretError {}

/// `service` is the bundle id, `name` is `"<store key>/<field>"` (design 7.1).
pub trait SecretStore: Send + Sync + 'static {
    fn get(&self, service: &str, name: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, service: &str, name: &str, value: &str) -> Result<(), SecretError>;
    fn delete(&self, service: &str, name: &str) -> Result<(), SecretError>;
}

/// In-memory `SecretStore` for tests.
#[derive(Clone, Default)]
pub struct MemorySecrets {
    values: Arc<Mutex<HashMap<(String, String), String>>>,
}

impl MemorySecrets {
    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<(String, String), String>> {
        self.values
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl SecretStore for MemorySecrets {
    fn get(&self, service: &str, name: &str) -> Result<Option<String>, SecretError> {
        Ok(self.map().get(&(service.into(), name.into())).cloned())
    }

    fn set(&self, service: &str, name: &str, value: &str) -> Result<(), SecretError> {
        self.map().insert((service.into(), name.into()), value.into());
        Ok(())
    }

    fn delete(&self, service: &str, name: &str) -> Result<(), SecretError> {
        self.map().remove(&(service.into(), name.into()));
        Ok(())
    }
}
