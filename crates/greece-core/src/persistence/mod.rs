//! Store persistence primitives and the default JSON file backend.

mod keyring;
mod secrets;
pub mod theme_sync;
pub mod ui_state;
pub mod window_sync;

#[cfg(feature = "keyring")]
pub use keyring::KeyringSecrets;
pub(crate) use keyring::install as install_secrets;
pub use keyring::{SecretChannel, secret_name, secrets_available};
pub use secrets::{MemorySecrets, SecretError, SecretField, SecretStore};

use gpui::{App, Global};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet, hash_map::Entry};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const ENVELOPE_VERSION: u32 = 1;

#[derive(Default)]
pub enum PersistValue {
    #[default]
    Missing,
    Present(Value),
}

impl<'de> serde::Deserialize<'de> for PersistValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Value::deserialize(deserializer).map(PersistValue::Present)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    App,
    User,
}

const RESERVED_NAMES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

const fn bytes_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Returns whether `name` is a legal store key (design 2.1): 1-48 bytes of
/// `[a-z0-9_-]`, no `--`, and not a Windows reserved name. `const` so the
/// derive can assert it at compile time.
pub const fn valid_key(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 48 {
        return false;
    }
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        let ok = byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_';
        if !ok || (byte == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-') {
            return false;
        }
        i += 1;
    }
    let mut j = 0;
    while j < RESERVED_NAMES.len() {
        if bytes_eq(bytes, RESERVED_NAMES[j].as_bytes()) {
            return false;
        }
        j += 1;
    }
    true
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreKey {
    pub name: String,
    pub part: Option<String>,
}

impl StoreKey {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            part: None,
        }
    }

    pub fn validate_name(name: &str) -> Result<(), StorageError> {
        if !valid_key(name) {
            return Err(StorageError::InvalidKey(name.to_owned()));
        }
        Ok(())
    }

    pub fn enc_part(part: &str) -> String {
        let mut encoded = String::new();
        for byte in part.as_bytes() {
            if byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_' {
                encoded.push(*byte as char);
            } else {
                encoded.push('%');
                encoded.push_str(&format!("{byte:02x}"));
            }
        }
        if encoded.len() > 64 {
            use sha2::{Digest, Sha256};
            let hash = Sha256::digest(part.as_bytes());
            let short_hash = hash[..16]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();
            return format!("h_{short_hash}");
        }
        encoded
    }

    pub fn file_name(&self) -> Result<String, StorageError> {
        Self::validate_name(&self.name)?;
        Ok(match &self.part {
            Some(part) => format!("{}--{}.json", self.name, Self::enc_part(part)),
            None => format!("{}.json", self.name),
        })
    }
}

#[derive(Debug)]
pub enum StorageError {
    Io(std::io::Error),
    Unavailable(String),
    Other(String),
    InvalidKey(String),
    NewerFile,
    NoUser,
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "storage I/O failed: {error}"),
            Self::Unavailable(reason) => write!(formatter, "storage unavailable: {reason}"),
            Self::Other(reason) => formatter.write_str(reason),
            Self::InvalidKey(name) => write!(formatter, "invalid persistence key `{name}`"),
            Self::NewerFile => formatter.write_str("persistence file is from a newer version"),
            Self::NoUser => formatter.write_str("no user is set for user-scoped persistence"),
        }
    }
}

impl std::error::Error for StorageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for StorageError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

pub trait Storage: Send + Sync + 'static {
    fn load(&self, key: &StoreKey) -> Result<Option<Vec<u8>>, StorageError>;
    fn save(&self, key: &StoreKey, bytes: &[u8]) -> Result<(), StorageError>;
    fn remove(&self, key: &StoreKey) -> Result<(), StorageError>;
    fn quarantine(&self, key: &StoreKey) -> Result<(), StorageError> {
        let _ = key;
        Ok(())
    }
}

#[derive(Clone)]
pub struct FileStorage {
    dir: Option<Arc<PathBuf>>,
}

impl FileStorage {
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: Some(Arc::new(dir.into())),
        }
    }

    /// A storage with no directory: every operation fails with `Unavailable`.
    pub fn unavailable() -> Self {
        Self { dir: None }
    }

    pub fn for_bundle(bundle_id: &str) -> Self {
        let dir = dirs::data_dir().map(|dir| Arc::new(dir.join(bundle_id)));
        if dir.is_none() {
            log::warn!("greece: no application data directory; persistence is off");
        }
        Self { dir }
    }

    fn path(&self, key: &StoreKey) -> Result<PathBuf, StorageError> {
        let name = key.file_name()?;
        self.dir.as_ref().map(|dir| dir.join(name)).ok_or_else(|| {
            StorageError::Unavailable(
                "no operating-system application data directory is available".into(),
            )
        })
    }

    fn quarantine_path(&self, key: &StoreKey) -> Result<PathBuf, StorageError> {
        Ok(self.path(key)?.with_extension("json.bad"))
    }

    fn clean_stale_temps(&self) {
        let Some(dir) = &self.dir else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(&**dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let pieces: Vec<_> = name.rsplit('.').collect();
            if pieces.len() < 5
                || pieces[0] != "tmp"
                || pieces[1].parse::<u128>().is_err()
                || pieces[2].parse::<u32>().is_err()
                || pieces[3] != "json"
            {
                continue;
            }
            let stale = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age > Duration::from_secs(60));
            if stale {
                if let Err(error) = std::fs::remove_file(entry.path()) {
                    log::warn!("greece: could not remove stale persistence temp file: {error}");
                }
            }
        }
    }
}

impl Storage for FileStorage {
    fn load(&self, key: &StoreKey) -> Result<Option<Vec<u8>>, StorageError> {
        self.clean_stale_temps();
        let path = self.path(key)?;
        match std::fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn save(&self, key: &StoreKey, bytes: &[u8]) -> Result<(), StorageError> {
        let path = self.path(key)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700))?;
            }
        }
        let temp = path.with_extension(format!(
            "json.{}.{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        if let Err(error) =
            std::io::Write::write_all(&mut file, bytes).and_then(|()| file.sync_all())
        {
            let _ = std::fs::remove_file(&temp);
            return Err(error.into());
        }
        drop(file);
        std::fs::rename(&temp, &path).or_else(|error| {
            #[cfg(windows)]
            {
                for delay in [20, 60, 180] {
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                    if std::fs::rename(&temp, &path).is_ok() {
                        return Ok(());
                    }
                }
            }
            let _ = std::fs::remove_file(&temp);
            Err(error)
        })?;
        #[cfg(unix)]
        if let Some(parent) = path.parent() {
            std::fs::File::open(parent)?.sync_all()?;
        }
        Ok(())
    }

    fn remove(&self, key: &StoreKey) -> Result<(), StorageError> {
        let path = self.path(key)?;
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    fn quarantine(&self, key: &StoreKey) -> Result<(), StorageError> {
        let path = self.path(key)?;
        match std::fs::metadata(&path) {
            Ok(metadata) if metadata.len() == 0 => match std::fs::remove_file(&path) {
                Ok(()) => return Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(error) => return Err(error.into()),
            },
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        }
        match std::fs::rename(&path, self.quarantine_path(key)?) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Envelope {
    pub greece: u32,
    pub version: u32,
    pub data: Value,
}

#[derive(Clone, Debug)]
pub enum PersistError {
    Damaged(String),
    Migration(String),
    NewerFile,
}

impl std::fmt::Display for PersistError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Damaged(reason) => write!(formatter, "invalid persisted data: {reason}"),
            Self::Migration(reason) => write!(formatter, "migration failed: {reason}"),
            Self::NewerFile => formatter.write_str("persistence file is from a newer version"),
        }
    }
}

impl std::error::Error for PersistError {}

/// Debounce between the last change notification and the write.
pub const DEBOUNCE: Duration = Duration::from_secs(1);

/// Per-store state that the plain `fn` pointers of [`PersistDef`] cannot capture.
struct Defaults<S>(Option<Value>, std::marker::PhantomData<fn() -> S>);
impl<S: 'static> Global for Defaults<S> {}

pub(crate) type SaveFn = fn(&mut App) -> Result<(), StorageError>;

#[derive(Clone, Copy)]
pub struct PersistDef {
    pub key: &'static str,
    pub version: u32,
    pub scope: Scope,
    pub storage: &'static str,
    pub load: fn(&mut App),
    pub save: SaveFn,
    pub watch: fn(&mut App),
    pub switch_user: fn(&mut App),
}

fn load_defaults_and_store<S: Persist>(cx: &mut App) {
    let entity = cx.global::<crate::store::StoreEntity<S>>().entity.clone();
    if let Ok(snapshot) = entity.read(cx).snapshot() {
        cx.set_global(Defaults::<S>(Some(snapshot), std::marker::PhantomData));
    }
    load_store::<S>(cx);
}

fn switch_user_store<S: Persist>(cx: &mut App) {
    let Some(defaults) = cx.try_global::<Defaults<S>>().and_then(|d| d.0.clone()) else {
        return;
    };
    let entity = cx.global::<crate::store::StoreEntity<S>>().entity.clone();
    entity.update(cx, |store, cx| {
        if let Err(error) = store.restore(defaults) {
            log::error!(
                "greece: failed to reset user-scoped store `{}`: {error:?}",
                S::KEY
            );
        }
        cx.notify();
    });
    load_store::<S>(cx);
}

fn watch_store<S: Persist>(cx: &mut App) {
    let entity = cx.global::<crate::store::StoreEntity<S>>().entity.clone();
    let generation = Arc::new(AtomicU64::new(0));
    cx.observe(&entity, move |_entity, cx| {
        save_secrets::<S>(cx);
        let current = generation.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        let generation = generation.clone();
        // gpui's clock, so tests can `advance_clock` past the debounce.
        cx.spawn(async move |cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            if generation.load(Ordering::SeqCst) != current {
                return;
            }
            let _ = cx.update(write_in_background::<S>);
        })
        .detach();
    })
    .detach();
}

fn write_in_background<S: Persist>(cx: &mut App) {
    let prepared = match prepare_write::<S>(cx) {
        Ok(Some(prepared)) => prepared,
        Ok(None) => return,
        Err(error) => {
            log::error!("greece: failed to snapshot store `{}`: {error:?}", S::KEY);
            return;
        }
    };
    let io = crate::io::Io::global(cx).clone();
    io.spawn_silent(
        async move {
            let PreparedWrite {
                storage,
                key,
                writer,
                generation,
                bytes,
                identity,
                baseline,
            } = prepared;
            tokio::task::spawn_blocking(move || {
                let result = writer.write(&*storage, &key, generation, &bytes);
                if result.is_ok() {
                    baseline
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .insert(identity, bytes);
                }
                result
            })
            .await
            .unwrap_or_else(|error| {
                Err(StorageError::Other(format!(
                    "background persistence task failed: {error}"
                )))
            })
        },
        cx,
        move |result, cx| {
            if let Err(error) = result {
                log::error!("greece: failed to save store `{}`: {error:?}", S::KEY);
                if let Some(persistence) = cx.try_global::<Persistence>() {
                    persistence.set_last_error(Some(format!("{}: {error}", S::KEY)));
                }
            }
        },
    )
    .detach();
}

impl PersistDef {
    pub fn of<S: Persist>(storage_name: &'static str) -> Self {
        Self {
            key: S::KEY,
            version: S::VERSION,
            scope: S::SCOPE,
            storage: storage_name,
            load: load_defaults_and_store::<S>,
            save: save::<S>,
            watch: watch_store::<S>,
            switch_user: switch_user_store::<S>,
        }
    }

    pub fn load(&self, cx: &mut App) {
        (self.load)(cx);
    }

    pub fn watch(&self, cx: &mut App) {
        (self.watch)(cx);
    }
}

pub trait Persist: crate::store::Store + Sized + 'static {
    const KEY: &'static str;
    const VERSION: u32;
    const SCOPE: Scope;
    const STORAGE: &'static str;

    fn snapshot(&self) -> Result<Value, PersistError>;
    fn restore(&mut self, data: Value) -> Result<(), PersistError>;
    fn migrate(_from: u32, data: Value) -> Result<Value, PersistError> {
        Ok(data)
    }
    /// Names of `#[persist(secret)]` fields. Empty unless the derive overrides it.
    fn secrets() -> &'static [SecretField] {
        &[]
    }
    /// Current secret values, for the keyring. Empty unless overridden.
    fn take_secrets(&self) -> Vec<(&'static str, Option<String>)> {
        Vec::new()
    }
    /// Sets one secret field after a keyring read. No-op unless overridden.
    fn put_secret(&mut self, _name: &str, _value: Option<String>) {}
}

pub(crate) struct Persistence {
    storages: HashMap<String, Arc<dyn Storage>>,
    bundle_id: String,
    user: Arc<Mutex<Option<String>>>,
    savers: Arc<Mutex<Vec<SaveFn>>>,
    user_switchers: Arc<Mutex<Vec<fn(&mut App)>>>,
    read_only: Arc<Mutex<HashSet<String>>>,
    writers: Arc<Mutex<HashMap<String, Arc<Writer>>>>,
    baselines: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    last_error: Arc<Mutex<Option<String>>>,
    /// Last secret value known to match the keyring, by keyring name (design 7.4). A name is
    /// present only after its read finished, so an early change cannot delete a stored secret.
    secret_last: Arc<Mutex<HashMap<String, Option<String>>>>,
}

impl Global for Persistence {}

struct Writer {
    lock: Mutex<()>,
    latest: AtomicU64,
    written: AtomicU64,
}

impl Writer {
    fn new() -> Self {
        Self {
            lock: Mutex::new(()),
            latest: AtomicU64::new(0),
            written: AtomicU64::new(0),
        }
    }

    fn next_generation(&self) -> u64 {
        self.latest.fetch_add(1, Ordering::SeqCst).wrapping_add(1)
    }

    fn write(
        &self,
        storage: &dyn Storage,
        key: &StoreKey,
        generation: u64,
        bytes: &[u8],
    ) -> Result<(), StorageError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if generation <= self.written.load(Ordering::SeqCst) {
            return Ok(());
        }
        storage.save(key, bytes)?;
        self.written.store(generation, Ordering::SeqCst);
        Ok(())
    }
}

struct PreparedWrite {
    storage: Arc<dyn Storage>,
    key: StoreKey,
    writer: Arc<Writer>,
    generation: u64,
    bytes: Vec<u8>,
    identity: String,
    baseline: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl Persistence {
    pub(crate) fn clone_handle(&self) -> Self {
        Self {
            storages: self.storages.clone(),
            bundle_id: self.bundle_id.clone(),
            user: self.user.clone(),
            savers: self.savers.clone(),
            user_switchers: self.user_switchers.clone(),
            read_only: self.read_only.clone(),
            writers: self.writers.clone(),
            baselines: self.baselines.clone(),
            last_error: self.last_error.clone(),
            secret_last: self.secret_last.clone(),
        }
    }

    pub(crate) fn register_saver(&self, saver: SaveFn) {
        self.savers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(saver);
    }
    pub(crate) fn register_user_switcher(&self, switcher: fn(&mut App)) {
        self.user_switchers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(switcher);
    }
    fn set_last_error(&self, error: Option<String>) {
        *self
            .last_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = error;
    }

    fn storage(&self, name: &str) -> Arc<dyn Storage> {
        self.storages
            .get(name)
            .unwrap_or_else(|| panic!("greece: unregistered persistence storage `{name}`"))
            .clone()
    }

    fn store_key(&self, name: &str, scope: Scope) -> StoreKey {
        let part = if scope == Scope::User {
            self.user
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
        } else {
            None
        };
        StoreKey {
            name: name.to_string(),
            part,
        }
    }

    fn read_only_key(storage: &str, key: &StoreKey) -> String {
        format!(
            "{storage}:{}",
            key.file_name().unwrap_or_else(|_| key.name.clone())
        )
    }

    fn is_read_only(&self, storage: &str, key: &StoreKey) -> bool {
        self.read_only
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains(&Self::read_only_key(storage, key))
    }

    fn mark_read_only(&self, storage: &str, key: &StoreKey) {
        self.read_only
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(Self::read_only_key(storage, key));
    }

    fn writer(&self, storage: &str, key: &StoreKey) -> Arc<Writer> {
        let identity = Self::read_only_key(storage, key);
        self.writers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(identity)
            .or_insert_with(|| Arc::new(Writer::new()))
            .clone()
    }
}

/// Unit tests of this crate never touch the real data dir: without `state_dir` they use memory.
fn default_storage(bundle_id: &str, state_dir: &Option<PathBuf>) -> Arc<dyn Storage> {
    match state_dir {
        Some(dir) => Arc::new(FileStorage::at(dir)),
        #[cfg(test)]
        None => Arc::new(MemoryStorage::default()),
        #[cfg(not(test))]
        None => Arc::new(FileStorage::for_bundle(bundle_id)),
    }
}

pub fn init(
    cx: &mut App,
    bundle_id: &str,
    storages: HashMap<String, Arc<dyn Storage>>,
    state_dir: Option<PathBuf>,
    stores: &[crate::store::StoreDef],
) {
    let mut storages = storages;
    if let Entry::Vacant(entry) = storages.entry("default".to_string()) {
        entry.insert(default_storage(bundle_id, &state_dir));
    }
    for store in stores {
        if let Some(persist) = &store.persist {
            if !storages.contains_key(persist.storage) {
                panic!(
                    "greece: store `{}` uses unregistered persistence storage `{}`",
                    persist.key, persist.storage
                );
            }
        }
    }
    let mut unique = HashSet::new();
    for store in stores {
        if let Some(persist) = &store.persist {
            let identity = (persist.key, persist.scope as u8, persist.storage);
            assert!(
                unique.insert(identity),
                "greece: duplicate persistence key `{}`",
                persist.key
            );
        }
    }
    cx.set_global(Persistence {
        storages,
        bundle_id: bundle_id.to_string(),
        user: Arc::new(Mutex::new(None)),
        savers: Arc::new(Mutex::new(Vec::new())),
        user_switchers: Arc::new(Mutex::new(Vec::new())),
        read_only: Arc::new(Mutex::new(HashSet::new())),
        writers: Arc::new(Mutex::new(HashMap::new())),
        baselines: Arc::new(Mutex::new(HashMap::new())),
        last_error: Arc::new(Mutex::new(None)),
        secret_last: Arc::new(Mutex::new(HashMap::new())),
    });
}

fn load_store<S: Persist>(cx: &mut App) {
    load_store_json::<S>(cx);
    load_secrets::<S>(cx);
}

/// Normal form of a secret value: an empty string is "no secret".
fn secret_value(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.is_empty())
}

/// Reads the secret fields of `S` through the channel on `Io` (design 7.4). The result is applied
/// on the main thread; the store notifies but no JSON write follows, since secrets are not in it.
fn load_secrets<S: Persist>(cx: &mut App) {
    let fields = S::secrets();
    if fields.is_empty() {
        return;
    }
    let (Some(channel), Some(io)) = (
        cx.try_global::<SecretChannel>().cloned(),
        cx.try_global::<crate::io::Io>().cloned(),
    ) else {
        return;
    };
    let persistence = cx.global::<Persistence>().clone_handle();
    let key = persistence.store_key(S::KEY, S::SCOPE);
    if S::SCOPE == Scope::User && key.part.is_none() {
        return;
    }
    let names: Vec<(&'static str, String)> = fields
        .iter()
        .map(|field| (field.name, secret_name(&key, field.name)))
        .collect();
    let read = {
        let names = names.clone();
        async move {
            let mut out = Vec::new();
            for (field, name) in names {
                out.push((field, channel.load(&name).await));
            }
            out
        }
    };
    io.spawn_silent(read, cx, move |results, cx| {
        if persistence.store_key(S::KEY, S::SCOPE) != key {
            return; // the user changed while reading
        }
        let entity = cx.global::<crate::store::StoreEntity<S>>().entity.clone();
        entity.update(cx, |store, cx| {
            let mut last = persistence
                .secret_last
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for (field, result) in results {
                let name = secret_name(&key, field);
                let value = match result {
                    Some(value) => {
                        store.put_secret(field, value.clone());
                        secret_value(value)
                    }
                    // Unavailable, timeout or error: keep the in-memory value.
                    None => store
                        .take_secrets()
                        .into_iter()
                        .find(|(taken, _)| *taken == field)
                        .and_then(|(_, value)| secret_value(value)),
                };
                last.insert(name, value);
            }
            cx.notify();
        });
    })
    .detach();
}

/// Writes the secret fields that changed since the last known keyring value, through the channel
/// on `Io`. Fields whose read has not finished are skipped.
fn save_secrets<S: Persist>(cx: &mut App) {
    if S::secrets().is_empty() {
        return;
    }
    let (Some(channel), Some(io)) = (
        cx.try_global::<SecretChannel>().cloned(),
        cx.try_global::<crate::io::Io>().cloned(),
    ) else {
        return;
    };
    let persistence = cx.global::<Persistence>().clone_handle();
    let key = persistence.store_key(S::KEY, S::SCOPE);
    if S::SCOPE == Scope::User && key.part.is_none() {
        return;
    }
    let entity = cx.global::<crate::store::StoreEntity<S>>().entity.clone();
    let current = entity.read(cx).take_secrets();
    let mut changed = Vec::new();
    {
        let mut last = persistence
            .secret_last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (field, value) in current {
            let name = secret_name(&key, field);
            let value = secret_value(value);
            if last.get(&name).is_some_and(|known| *known != value) {
                last.insert(name.clone(), value.clone());
                changed.push((name, value));
            }
        }
    }
    if changed.is_empty() {
        return;
    }
    io.spawn_silent(
        async move {
            for (name, value) in changed {
                channel.save(&name, value).await;
            }
        },
        cx,
        |(), _| {},
    )
    .detach();
}

fn load_store_json<S: Persist>(cx: &mut App) {
    let persistence = cx.global::<Persistence>().clone_handle();
    let key = persistence.store_key(S::KEY, S::SCOPE);
    if S::SCOPE == Scope::User && key.part.is_none() {
        return;
    }
    let storage = persistence.storage(S::STORAGE);
    let bytes = match storage.load(&key) {
        Ok(bytes) => bytes,
        Err(error) => {
            log::warn!(
                "greece: failed to load persistent store `{}`: {error:?}",
                S::KEY
            );
            persistence.mark_read_only(S::STORAGE, &key);
            return;
        }
    };
    let Some(bytes) = bytes else {
        if let Ok(bytes) = encoded_snapshot::<S>(cx) {
            persistence
                .baselines
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(Persistence::read_only_key(S::STORAGE, &key), bytes);
        }
        return;
    };
    let identity = Persistence::read_only_key(S::STORAGE, &key);
    persistence
        .baselines
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(identity, bytes.clone());
    let envelope = serde_json::from_slice::<Envelope>(&bytes);
    match envelope {
        Ok(envelope) if envelope.greece > ENVELOPE_VERSION => {
            log::warn!(
                "greece: envelope from a newer Greece version for store `{}`",
                S::KEY
            );
            persistence.mark_read_only(S::STORAGE, &key);
        }
        Ok(envelope) if envelope.version > S::VERSION => {
            log::warn!("greece: store `{}` is from a newer version", S::KEY);
            persistence.mark_read_only(S::STORAGE, &key);
        }
        Ok(envelope) if envelope.version < S::VERSION => {
            match S::migrate(envelope.version, envelope.data) {
                Ok(data) => {
                    if let Err(error) = restore_store::<S>(cx, data) {
                        log::warn!(
                            "greece: could not restore persistent store `{}`: {error:?}",
                            S::KEY
                        );
                        quarantine_and_recover::<S>(cx, &*storage, &key);
                    } else {
                        if let Err(error) = save::<S>(cx) {
                            log::error!(
                                "greece: failed to save migrated store `{}`: {error}",
                                S::KEY
                            );
                        }
                    }
                }
                Err(error) => {
                    log::warn!(
                        "greece: migration failed for store `{}`: {:?}",
                        S::KEY,
                        error
                    );
                    quarantine_and_recover::<S>(cx, &*storage, &key);
                }
            }
        }
        Ok(envelope) => {
            if let Err(error) = restore_store::<S>(cx, envelope.data) {
                log::warn!(
                    "greece: could not restore persistent store `{}`: {error:?}",
                    S::KEY
                );
                quarantine_and_recover::<S>(cx, &*storage, &key);
            } else if let Ok(bytes) = encoded_snapshot::<S>(cx) {
                persistence
                    .baselines
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .insert(Persistence::read_only_key(S::STORAGE, &key), bytes);
            }
        }
        Err(error) => {
            log::warn!("greece: damaged persistent store `{}`: {error}", S::KEY);
            quarantine_and_recover::<S>(cx, &*storage, &key);
        }
    }
}

fn quarantine_and_recover<S: Persist>(cx: &mut App, storage: &dyn Storage, key: &StoreKey) {
    if let Err(error) = storage.quarantine(key) {
        log::error!(
            "greece: failed to quarantine invalid store `{}`; preserving original file: {error}",
            S::KEY
        );
        return;
    }
    if let Err(error) = save::<S>(cx) {
        log::error!(
            "greece: failed to save recovered store `{}`: {error}",
            S::KEY
        );
    }
}

fn restore_store<S: Persist>(cx: &mut App, data: Value) -> Result<(), PersistError> {
    let entity = cx.global::<crate::store::StoreEntity<S>>().entity.clone();
    let mut restore_result = Ok(());
    entity.update(cx, |store, _cx| {
        restore_result = store.restore(data);
    });
    restore_result
}

fn prepare_write<S: Persist>(cx: &App) -> Result<Option<PreparedWrite>, StorageError> {
    let persistence = cx.global::<Persistence>();
    let storage = persistence.storage(S::STORAGE);
    let key = persistence.store_key(S::KEY, S::SCOPE);
    if S::SCOPE == Scope::User && key.part.is_none() {
        return Err(StorageError::NoUser);
    }
    if persistence.is_read_only(S::STORAGE, &key) {
        return Err(StorageError::NewerFile);
    }
    let bytes = encoded_snapshot::<S>(cx)?;
    let identity = Persistence::read_only_key(S::STORAGE, &key);
    if persistence
        .baselines
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&identity)
        .is_some_and(|existing| existing == &bytes)
    {
        return Ok(None);
    }
    let writer = persistence.writer(S::STORAGE, &key);
    let generation = writer.next_generation();
    Ok(Some(PreparedWrite {
        storage,
        key,
        writer,
        generation,
        bytes,
        identity,
        baseline: persistence.baselines.clone(),
    }))
}

fn encoded_snapshot<S: Persist>(cx: &App) -> Result<Vec<u8>, StorageError> {
    let entity = cx.global::<crate::store::StoreEntity<S>>().entity.clone();
    let snapshot = entity
        .read(cx)
        .snapshot()
        .map_err(|error| StorageError::Other(format!("snapshot failed: {error:?}")))?;
    let envelope = Envelope {
        greece: ENVELOPE_VERSION,
        version: S::VERSION,
        data: snapshot,
    };
    serde_json::to_vec(&envelope).map_err(|error| {
        StorageError::Other(format!("failed to serialize persistence envelope: {error}"))
    })
}

pub fn save<S: Persist>(cx: &mut App) -> Result<(), StorageError> {
    let Some(prepared) = prepare_write::<S>(cx)? else {
        return Ok(());
    };
    prepared.writer.write(
        &*prepared.storage,
        &prepared.key,
        prepared.generation,
        &prepared.bytes,
    )?;
    prepared
        .baseline
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(prepared.identity, prepared.bytes);
    Ok(())
}

pub fn reset<S: Persist>(cx: &mut App) -> Result<(), StorageError> {
    let persistence = cx.global::<Persistence>().clone_handle();
    let storage = persistence.storage(S::STORAGE);
    let key = persistence.store_key(S::KEY, S::SCOPE);
    storage.remove(&key)?;
    let identity = Persistence::read_only_key(S::STORAGE, &key);
    persistence
        .read_only
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&identity);
    persistence
        .baselines
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&identity);
    Ok(())
}

/// The most recent background or flush write error, if any.
pub fn last_error(cx: &App) -> Option<String> {
    cx.try_global::<Persistence>().and_then(|persistence| {
        persistence
            .last_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    })
}

pub fn save_all(cx: &mut App) {
    let savers = cx
        .try_global::<Persistence>()
        .map(|persistence| {
            persistence
                .savers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
        })
        .unwrap_or_default();
    for saver in savers {
        if let Err(error) = saver(cx) {
            if !matches!(error, StorageError::NoUser | StorageError::NewerFile) {
                log::error!("greece: failed to save persistent state: {:?}", error);
                if let Some(persistence) = cx.try_global::<Persistence>() {
                    persistence.set_last_error(Some(error.to_string()));
                }
            }
        }
    }
}

pub fn set_user(id: impl Into<String>, cx: &mut App) {
    if let Some(persistence) = cx
        .try_global::<Persistence>()
        .map(Persistence::clone_handle)
    {
        let id = id.into();
        let previous = persistence
            .user
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if previous.as_deref() == Some(id.as_str()) {
            return;
        }
        save_all(cx);
        *persistence
            .user
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(id);
        let switchers = persistence
            .user_switchers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        for switch in switchers {
            switch(cx);
        }
    }
}

#[derive(Clone, Default)]
pub struct MemoryStorage {
    values: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl Storage for MemoryStorage {
    fn load(&self, key: &StoreKey) -> Result<Option<Vec<u8>>, StorageError> {
        let name = key.file_name()?;
        Ok(self.values.lock().unwrap().get(&name).cloned())
    }

    fn save(&self, key: &StoreKey, bytes: &[u8]) -> Result<(), StorageError> {
        let name = key.file_name()?;
        self.values.lock().unwrap().insert(name, bytes.to_vec());
        Ok(())
    }

    fn remove(&self, key: &StoreKey) -> Result<(), StorageError> {
        let name = key.file_name()?;
        self.values.lock().unwrap().remove(&name);
        Ok(())
    }

    fn quarantine(&self, key: &StoreKey) -> Result<(), StorageError> {
        let name = key.file_name()?;
        let bad_name = name.strip_suffix(".json").unwrap_or(&name).to_string() + ".json.bad";
        let mut values = self.values.lock().unwrap();
        if values.get(&name).is_some_and(Vec::is_empty) {
            values.remove(&name);
        } else if let Some(bytes) = values.remove(&name) {
            values.insert(bad_name, bytes);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enc_part_is_injective_for_case_and_separators() {
        assert_ne!(StoreKey::enc_part("User-A"), StoreKey::enc_part("user-a"));
        assert_ne!(StoreKey::enc_part("a/b"), StoreKey::enc_part("a_b"));
    }

    #[test]
    fn memory_storage_round_trips_bytes() {
        let storage = MemoryStorage::default();
        let key = StoreKey::new("cart");
        assert!(storage.load(&key).unwrap().is_none());
        storage.save(&key, b"payload").unwrap();
        assert_eq!(storage.load(&key).unwrap(), Some(b"payload".to_vec()));
        storage.remove(&key).unwrap();
        assert!(storage.load(&key).unwrap().is_none());
    }

    #[test]
    fn file_name_encodes_user_scope() {
        let key = StoreKey {
            name: "cart".to_string(),
            part: Some("User-A".to_string()),
        };
        assert_eq!(key.file_name().unwrap(), "cart--%55ser%2d%41.json");
    }
}
