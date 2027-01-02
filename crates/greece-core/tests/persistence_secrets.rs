use greece_core::gpui::{App, AppContext as _, TestAppContext};
use greece_core::persistence::{
    self, MemorySecrets, MemoryStorage, Persist, PersistDef, SecretChannel, SecretError,
    SecretStore, Storage, StoreKey,
};
use greece_core::{Io, Store as _, StoreEntity, init_stores};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default, greece_macros::Store, greece_macros::Persist)]
#[persist(key = "vault")]
struct Vault {
    #[persist]
    count: usize,
    #[persist(secret)]
    token: Option<String>,
}

fn start(cx: &mut App, memory: &MemoryStorage, secrets: Arc<dyn SecretStore>) {
    let mut def = Vault::store_def();
    def.persist = Some(PersistDef::of::<Vault>(Vault::STORAGE));
    let stores = vec![def];
    let mut backends: HashMap<String, Arc<dyn Storage>> = HashMap::new();
    backends.insert("default".into(), Arc::new(memory.clone()));
    persistence::init(cx, "test.bundle", backends, None, &stores);
    cx.set_global(SecretChannel::new("test.bundle", secrets));
    cx.set_global(Io::new());
    init_stores(cx, stores);
}

fn set_token(cx: &mut App, token: &str) {
    let store = cx.global::<StoreEntity<Vault>>().entity.clone();
    store.update(cx, |store, cx| {
        store.token = Some(token.into());
        store.count += 1;
        cx.notify();
    });
}

#[gpui::test]
fn secret_is_read_from_keyring_written_to_it_and_never_in_json(cx: &mut TestAppContext) {
    let memory = MemoryStorage::default();
    let secrets = MemorySecrets::default();
    secrets.set("test.bundle", "vault/token", "old").unwrap();
    cx.update(|cx| start(cx, &memory, Arc::new(secrets.clone())));
    cx.run_until_parked();
    cx.update(|cx| {
        let store = cx.global::<StoreEntity<Vault>>().entity.clone();
        assert_eq!(store.read(cx).token.as_deref(), Some("old"));
        set_token(cx, "s3cret");
        persistence::save::<Vault>(cx).unwrap();
    });
    cx.run_until_parked();
    assert_eq!(
        secrets
            .get("test.bundle", "vault/token")
            .unwrap()
            .as_deref(),
        Some("s3cret")
    );
    let bytes = memory.load(&StoreKey::new("vault")).unwrap().unwrap();
    assert!(!String::from_utf8(bytes).unwrap().contains("s3cret"));
}

struct Down(AtomicUsize);

impl SecretStore for Down {
    fn get(&self, _: &str, _: &str) -> Result<Option<String>, SecretError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(SecretError::Unavailable("no bus".into()))
    }
    fn set(&self, s: &str, n: &str, _: &str) -> Result<(), SecretError> {
        self.get(s, n).map(|_| ())
    }
    fn delete(&self, s: &str, n: &str) -> Result<(), SecretError> {
        self.get(s, n).map(|_| ())
    }
}

#[gpui::test]
fn unavailable_keyring_keeps_value_in_memory_and_is_not_retried(cx: &mut TestAppContext) {
    let memory = MemoryStorage::default();
    let down = Arc::new(Down(AtomicUsize::new(0)));
    cx.update(|cx| start(cx, &memory, down.clone()));
    cx.run_until_parked();
    cx.update(|cx| {
        set_token(cx, "one");
        set_token(cx, "two");
        persistence::save::<Vault>(cx).unwrap();
    });
    cx.run_until_parked();
    cx.update(|cx| {
        let store = cx.global::<StoreEntity<Vault>>().entity.clone();
        assert_eq!(store.read(cx).token.as_deref(), Some("two"));
    });
    // One failed read; the channel is memory-only after it, so no later call.
    assert_eq!(down.0.load(Ordering::SeqCst), 1);
    let bytes = memory.load(&StoreKey::new("vault")).unwrap().unwrap();
    assert!(!String::from_utf8(bytes).unwrap().contains("two"));
}
