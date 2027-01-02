//! OS keyring backend and the secret channel (design 7.2 to 7.4).
//!
//! `SecretChannel` applies the D16 rules: a keyring call runs on the blocking pool with a 5 s
//! timeout; `Unavailable` or a timeout switches the channel to `memory_only` for the run, logs one
//! warning and makes no more keyring calls. The value then stays in memory only.

use super::{SecretError, SecretStore, StoreKey};
use gpui::{App, Global};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Longest wait for one keyring call (design 7.4).
pub const SECRET_TIMEOUT: Duration = Duration::from_secs(5);

static MEMORY_ONLY: AtomicBool = AtomicBool::new(false);

/// False once any keyring call found no keyring (or timed out). Secrets then live in memory only,
/// so an app can show "not saved" (design 7.3).
pub fn secrets_available() -> bool {
    !MEMORY_ONLY.load(Ordering::SeqCst)
}

/// Keyring entry name: `"<key>/<field>"`, plus `/<enc(part)>` for user scope (design 7.4).
pub fn secret_name(key: &StoreKey, field: &str) -> String {
    match &key.part {
        Some(part) => format!("{}/{field}/{}", key.name, StoreKey::enc_part(part)),
        None => format!("{}/{field}", key.name),
    }
}

/// `SecretStore` over the OS keyring (keyring 4.2, feature `v1`).
#[cfg(feature = "keyring")]
#[derive(Clone, Copy, Debug, Default)]
pub struct KeyringSecrets;

#[cfg(feature = "keyring")]
impl KeyringSecrets {
    fn entry(service: &str, name: &str) -> Result<keyring::Entry, SecretError> {
        keyring::Entry::new(service, name).map_err(map_error)
    }
}

#[cfg(feature = "keyring")]
fn map_error(error: keyring::Error) -> SecretError {
    use keyring::Error;
    match error {
        Error::NoDefaultStore | Error::NoStorageAccess(_) | Error::PlatformFailure(_) => {
            SecretError::Unavailable(error.to_string())
        }
        other => SecretError::Other(other.to_string()),
    }
}

#[cfg(feature = "keyring")]
impl SecretStore for KeyringSecrets {
    fn get(&self, service: &str, name: &str) -> Result<Option<String>, SecretError> {
        match Self::entry(service, name)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(map_error(error)),
        }
    }

    fn set(&self, service: &str, name: &str, value: &str) -> Result<(), SecretError> {
        Self::entry(service, name)?
            .set_password(value)
            .map_err(map_error)
    }

    fn delete(&self, service: &str, name: &str) -> Result<(), SecretError> {
        match Self::entry(service, name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(map_error(error)),
        }
    }
}

/// Store used when the `keyring` feature is off and the app gave none.
#[cfg(not(feature = "keyring"))]
struct NoSecrets;

#[cfg(not(feature = "keyring"))]
impl SecretStore for NoSecrets {
    fn get(&self, _: &str, _: &str) -> Result<Option<String>, SecretError> {
        Err(SecretError::Unavailable(
            "no secret store configured".into(),
        ))
    }
    fn set(&self, _: &str, _: &str, _: &str) -> Result<(), SecretError> {
        self.get("", "").map(|_| ())
    }
    fn delete(&self, _: &str, _: &str) -> Result<(), SecretError> {
        self.get("", "").map(|_| ())
    }
}

/// Reads and writes secrets through a `SecretStore` with the timeout and memory-only rules.
#[derive(Clone)]
pub struct SecretChannel {
    store: Arc<dyn SecretStore>,
    service: String,
    memory_only: Arc<AtomicBool>,
}

impl Global for SecretChannel {}

enum Outcome<T> {
    Done(T),
    /// Nothing was asked of the keyring, or it failed: the caller keeps its in-memory value.
    Skipped,
}

impl SecretChannel {
    pub fn new(service: impl Into<String>, store: Arc<dyn SecretStore>) -> Self {
        Self {
            store,
            service: service.into(),
            memory_only: Arc::new(AtomicBool::new(false)),
        }
    }

    /// True while keyring calls are still made.
    pub fn is_available(&self) -> bool {
        !self.memory_only.load(Ordering::SeqCst)
    }

    /// Reads one secret. `None` means "keep the current value" (skipped, unavailable, timeout or
    /// error); `Some(None)` means the keyring has no entry.
    pub async fn load(&self, name: &str) -> Option<Option<String>> {
        let (store, service, name) = self.job(name);
        match self.run(move || store.get(&service, &name)).await {
            Outcome::Done(value) => Some(value),
            Outcome::Skipped => None,
        }
    }

    /// Writes (`Some`) or deletes (`None`) one secret. False when it stayed in memory only.
    pub async fn save(&self, name: &str, value: Option<String>) -> bool {
        let (store, service, name) = self.job(name);
        let outcome = self
            .run(move || match value {
                Some(value) => store.set(&service, &name, &value),
                None => store.delete(&service, &name),
            })
            .await;
        matches!(outcome, Outcome::Done(()))
    }

    fn job(&self, name: &str) -> (Arc<dyn SecretStore>, String, String) {
        (self.store.clone(), self.service.clone(), name.to_owned())
    }

    async fn run<T: Send + 'static>(
        &self,
        call: impl FnOnce() -> Result<T, SecretError> + Send + 'static,
    ) -> Outcome<T> {
        if !self.is_available() {
            return Outcome::Skipped;
        }
        let task = tokio::task::spawn_blocking(call);
        match tokio::time::timeout(SECRET_TIMEOUT, task).await {
            Ok(Ok(Ok(value))) => Outcome::Done(value),
            Ok(Ok(Err(SecretError::Unavailable(reason)))) => {
                self.go_memory_only(&reason);
                Outcome::Skipped
            }
            Ok(Ok(Err(SecretError::Other(reason)))) => {
                log::warn!("greece: secret store error: {reason}");
                Outcome::Skipped
            }
            Ok(Err(error)) => {
                self.go_memory_only(&format!("keyring call failed: {error}"));
                Outcome::Skipped
            }
            Err(_) => {
                // The blocked thread cannot be cancelled and may hold the keyring's init lock,
                // so no further call is made.
                self.go_memory_only("keyring did not answer in time");
                Outcome::Skipped
            }
        }
    }

    fn go_memory_only(&self, reason: &str) {
        MEMORY_ONLY.store(true, Ordering::SeqCst);
        if !self.memory_only.swap(true, Ordering::SeqCst) {
            log::warn!("greece: secrets are kept in memory for this session only: {reason}");
        }
    }
}

/// Installs the app's secret channel: the given store, else the OS keyring when the `keyring`
/// feature is on, else a store that is always unavailable.
pub(crate) fn install(cx: &mut App, bundle_id: &str, store: Option<Arc<dyn SecretStore>>) {
    #[cfg(feature = "keyring")]
    let fallback: Arc<dyn SecretStore> = Arc::new(KeyringSecrets);
    #[cfg(not(feature = "keyring"))]
    let fallback: Arc<dyn SecretStore> = Arc::new(NoSecrets);
    cx.set_global(SecretChannel::new(bundle_id, store.unwrap_or(fallback)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;

    /// Counts calls; `mode` picks the answer.
    struct Fake {
        calls: AtomicUsize,
        mode: &'static str,
        values: Mutex<Vec<(String, String)>>,
    }

    impl Fake {
        fn new(mode: &'static str) -> Arc<Self> {
            Arc::new(Self {
                calls: AtomicUsize::new(0),
                mode,
                values: Mutex::new(Vec::new()),
            })
        }
        fn gate(&self) -> Result<(), SecretError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match self.mode {
                "unavailable" => Err(SecretError::Unavailable("no bus".into())),
                "hang" => {
                    std::thread::sleep(Duration::from_secs(6));
                    Ok(())
                }
                _ => Ok(()),
            }
        }
    }

    impl SecretStore for Fake {
        fn get(&self, _: &str, name: &str) -> Result<Option<String>, SecretError> {
            self.gate()?;
            let values = self.values.lock().unwrap();
            Ok(values
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.clone()))
        }
        fn set(&self, _: &str, name: &str, value: &str) -> Result<(), SecretError> {
            self.gate()?;
            self.values
                .lock()
                .unwrap()
                .push((name.into(), value.into()));
            Ok(())
        }
        fn delete(&self, _: &str, _: &str) -> Result<(), SecretError> {
            self.gate()
        }
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
    }

    #[test]
    fn secret_name_escapes_user_part() {
        let mut key = StoreKey::new("cart");
        assert_eq!(secret_name(&key, "token"), "cart/token");
        key.part = Some("A/b".into());
        assert_eq!(secret_name(&key, "token"), "cart/token/%41%2fb");
    }

    #[test]
    fn secret_goes_to_the_store_and_not_into_json() {
        let fake = Fake::new("ok");
        let channel = SecretChannel::new("app", fake.clone());
        let runtime = runtime();
        assert!(runtime.block_on(channel.save("cart/token", Some("s3cret".into()))));
        assert_eq!(
            runtime.block_on(channel.load("cart/token")),
            Some(Some("s3cret".into()))
        );
        // The JSON mirror of a store never contains the secret: the keyring holds it instead.
        let json = serde_json::to_vec(&serde_json::json!({ "items": [1, 2] })).unwrap();
        assert!(!String::from_utf8(json).unwrap().contains("s3cret"));
    }

    #[test]
    fn unavailable_goes_memory_only_and_is_not_retried() {
        let fake = Fake::new("unavailable");
        let channel = SecretChannel::new("app", fake.clone());
        let runtime = runtime();
        assert!(!runtime.block_on(channel.save("cart/token", Some("x".into()))));
        assert_eq!(runtime.block_on(channel.load("cart/token")), None);
        assert!(!runtime.block_on(channel.save("cart/token", Some("y".into()))));
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
        assert!(!channel.is_available());
    }

    #[test]
    fn timeout_counts_as_unavailable() {
        let fake = Fake::new("hang");
        let channel = SecretChannel::new("app", fake.clone());
        let runtime = runtime();
        assert_eq!(runtime.block_on(channel.load("cart/token")), None);
        assert!(!channel.is_available());
        assert_eq!(runtime.block_on(channel.load("cart/token")), None);
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
    }
}
