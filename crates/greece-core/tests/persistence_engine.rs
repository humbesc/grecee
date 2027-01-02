use greece_core::gpui::{App, AppContext as _, TestAppContext, TestBackgroundExecutorExt as _};
use greece_core::persistence::{
    self, Envelope, FileStorage, MemoryStorage, Persist, PersistDef, Scope, Storage, StoreKey,
};
use greece_core::{Io, StoreEntity, init_stores};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default, greece_macros::Store, greece_macros::Persist)]
#[persist(key = "engine-test")]
struct EngineStore {
    #[persist]
    value: usize,
}

#[derive(Default, greece_macros::Store, greece_macros::Persist)]
#[persist(key = "newer-test")]
struct NewerStore {
    #[persist]
    value: usize,
}

#[derive(Default, greece_macros::Store, greece_macros::Persist)]
#[persist(key = "user-test", scope = "user")]
struct UserStore {
    #[persist]
    value: usize,
}

#[derive(Default, greece_macros::Store, greece_macros::Persist)]
#[persist(key = "damaged-test")]
struct DamagedStore {
    #[persist]
    value: usize,
}

#[derive(Default, greece_macros::Store, greece_macros::Persist)]
#[persist(key = "serialize-failure-test")]
struct SerializeFailureStore {
    #[persist]
    value: SerializeFailure,
}

#[derive(Default)]
struct SerializeFailure;

impl Serialize for SerializeFailure {
    fn serialize<S>(&self, _serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        Err(serde::ser::Error::custom(
            "intentional serialization failure",
        ))
    }
}

impl<'de> Deserialize<'de> for SerializeFailure {
    fn deserialize<D>(_deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(Self)
    }
}

fn persisted_def<S: Persist>() -> greece_core::StoreDef {
    let mut def = S::store_def();
    def.persist = Some(PersistDef::of::<S>(S::STORAGE));
    def
}

fn init_engine<S: Persist>(cx: &mut App, memory: &MemoryStorage) {
    let mut backends: HashMap<String, Arc<dyn Storage>> = HashMap::new();
    backends.insert("default".into(), Arc::new(memory.clone()));
    init_engine_with_storage::<S>(cx, backends);
}

fn init_engine_with_storage<S: Persist>(cx: &mut App, backends: HashMap<String, Arc<dyn Storage>>) {
    let stores = vec![persisted_def::<S>()];
    persistence::init(cx, "test.bundle", backends, None, &stores);
    cx.set_global(Io::new());
    init_stores(cx, stores);
}

#[gpui::test]
fn load_and_save_round_trip_uses_memory_storage(cx: &mut TestAppContext) {
    let memory = MemoryStorage::default();
    let key = StoreKey::new(EngineStore::KEY);
    let bytes = serde_json::to_vec(&Envelope {
        greece: persistence::ENVELOPE_VERSION,
        version: EngineStore::VERSION,
        data: serde_json::json!({ "value": 8 }),
    })
    .unwrap();
    memory.save(&key, &bytes).unwrap();

    cx.update(|cx| {
        init_engine::<EngineStore>(cx, &memory);
        let store = cx.global::<StoreEntity<EngineStore>>().entity.clone();
        assert_eq!(store.read(cx).value, 8);
        store.update(cx, |store, cx| {
            store.value = 13;
            cx.notify();
        });
        persistence::save::<EngineStore>(cx).unwrap();
    });

    let saved = memory.load(&key).unwrap().unwrap();
    let envelope: Envelope = serde_json::from_slice(&saved).unwrap();
    assert_eq!(envelope.data["value"], 13);
}

#[gpui::test]
fn newer_file_is_read_only_and_left_byte_identical(cx: &mut TestAppContext) {
    let memory = MemoryStorage::default();
    let key = StoreKey::new(NewerStore::KEY);
    let original = serde_json::to_vec(&Envelope {
        greece: persistence::ENVELOPE_VERSION,
        version: NewerStore::VERSION + 1,
        data: serde_json::json!({ "value": 42, "future": true }),
    })
    .unwrap();
    memory.save(&key, &original).unwrap();

    cx.update(|cx| {
        init_engine::<NewerStore>(cx, &memory);
        let store = cx.global::<StoreEntity<NewerStore>>().entity.clone();
        store.update(cx, |store, cx| {
            store.value = 5;
            cx.notify();
        });
        assert!(matches!(
            persistence::save::<NewerStore>(cx),
            Err(persistence::StorageError::NewerFile)
        ));
    });
    assert_eq!(memory.load(&key).unwrap().unwrap(), original);
}

#[gpui::test]
fn switching_users_saves_and_restores_their_separate_state(cx: &mut TestAppContext) {
    let memory = MemoryStorage::default();
    cx.update(|cx| {
        init_engine::<UserStore>(cx, &memory);
        persistence::set_user("alice", cx);
        let store = cx.global::<StoreEntity<UserStore>>().entity.clone();
        store.update(cx, |store, cx| {
            store.value = 9;
            cx.notify();
        });
        persistence::save::<UserStore>(cx).unwrap();

        persistence::set_user("bob", cx);
        assert_eq!(store.read(cx).value, 0);
        persistence::set_user("alice", cx);
        assert_eq!(store.read(cx).value, 9);
    });
    assert!(
        memory
            .load(&StoreKey {
                name: UserStore::KEY.into(),
                part: Some("alice".into())
            })
            .unwrap()
            .is_some()
    );
    assert_eq!(UserStore::SCOPE, Scope::User);
}

#[gpui::test]
fn damaged_store_is_quarantined_before_defaults_are_saved(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let storage = FileStorage::at(dir.path());
    let mut backends: HashMap<String, Arc<dyn Storage>> = HashMap::new();
    backends.insert("default".into(), Arc::new(storage));
    std::fs::write(dir.path().join("damaged-test.json"), b"{").unwrap();

    cx.update(|cx| init_engine_with_storage::<DamagedStore>(cx, backends));

    let recovered: Envelope =
        serde_json::from_slice(&std::fs::read(dir.path().join("damaged-test.json")).unwrap())
            .unwrap();
    assert_eq!(recovered.data["value"], 0);
    assert_eq!(
        std::fs::read(dir.path().join("damaged-test.json.bad")).unwrap(),
        b"{"
    );
}

#[gpui::test]
fn failed_snapshot_does_not_replace_existing_data(cx: &mut TestAppContext) {
    let memory = MemoryStorage::default();
    let key = StoreKey::new(SerializeFailureStore::KEY);
    let original = serde_json::to_vec(&Envelope {
        greece: persistence::ENVELOPE_VERSION,
        version: SerializeFailureStore::VERSION,
        data: serde_json::json!({ "value": null }),
    })
    .unwrap();
    memory.save(&key, &original).unwrap();

    cx.update(|cx| {
        init_engine::<SerializeFailureStore>(cx, &memory);
        assert!(persistence::save::<SerializeFailureStore>(cx).is_err());
    });

    assert_eq!(memory.load(&key).unwrap().unwrap(), original);
}

#[test]
fn file_storage_quarantines_bad_data_and_ignores_stale_temps() {
    let dir = tempfile::tempdir().unwrap();
    let storage = FileStorage::at(dir.path());
    let key = StoreKey::new("file-test");
    storage.save(&key, b"payload").unwrap();
    let stale_temp = dir.path().join("file-test.json.123.456.tmp");
    let file = std::fs::File::create(&stale_temp).unwrap();
    file.set_times(
        std::fs::FileTimes::new()
            .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(120)),
    )
    .unwrap();
    assert_eq!(storage.load(&key).unwrap(), Some(b"payload".to_vec()));
    assert!(!stale_temp.exists());
    storage.quarantine(&key).unwrap();
    assert!(!dir.path().join("file-test.json").exists());
    assert_eq!(
        std::fs::read(dir.path().join("file-test.json.bad")).unwrap(),
        b"payload"
    );
}

#[test]
fn valid_key_cases() {
    for good in ["cart", "a", "my-key_1", &"a".repeat(48)] {
        assert!(persistence::valid_key(good), "{good}");
    }
    for bad in ["", "Cart", "a--b", "con", "com1", "lpt9", "a b", "a.b", &"a".repeat(49)] {
        assert!(!persistence::valid_key(bad), "{bad}");
    }
}

#[gpui::test]
fn debounce_collapses_notifies_into_one_write(cx: &mut TestAppContext) {
    let memory = MemoryStorage::default();
    let key = StoreKey::new(EngineStore::KEY);
    cx.update(|cx| init_engine::<EngineStore>(cx, &memory));
    for value in 1..=5 {
        cx.update(|cx| {
            let store = cx.global::<StoreEntity<EngineStore>>().entity.clone();
            store.update(cx, |store, cx| {
                store.value = value;
                cx.notify();
            });
        });
        cx.executor().advance_clock(std::time::Duration::from_millis(100));
    }
    cx.run_until_parked();
    assert!(memory.load(&key).unwrap().is_none(), "no write inside the debounce");
    cx.executor().advance_clock(persistence::DEBOUNCE);
    cx.run_until_parked();
    let saved = memory.load(&key).unwrap().expect("written after debounce");
    let envelope: Envelope = serde_json::from_slice(&saved).unwrap();
    assert_eq!(envelope.data["value"], 5);
}

#[gpui::test]
fn save_all_flushes_without_waiting(cx: &mut TestAppContext) {
    let memory = MemoryStorage::default();
    let key = StoreKey::new(EngineStore::KEY);
    cx.update(|cx| {
        init_engine::<EngineStore>(cx, &memory);
        let store = cx.global::<StoreEntity<EngineStore>>().entity.clone();
        store.update(cx, |store, cx| {
            store.value = 9;
            cx.notify();
        });
        persistence::save_all(cx);
    });
    let saved = memory.load(&key).unwrap().expect("flushed");
    let envelope: Envelope = serde_json::from_slice(&saved).unwrap();
    assert_eq!(envelope.data["value"], 9);
}

#[gpui::test]
fn no_state_dir_means_persistence_off(cx: &mut TestAppContext) {
    let mut backends: HashMap<String, Arc<dyn Storage>> = HashMap::new();
    backends.insert("default".into(), Arc::new(FileStorage::unavailable()));
    cx.update(|cx| {
        init_engine_with_storage::<EngineStore>(cx, backends);
        let store = cx.global::<StoreEntity<EngineStore>>().entity.clone();
        assert_eq!(store.read(cx).value, 0);
        assert!(persistence::save::<EngineStore>(cx).is_err());
    });
}
