use greece_core::gpui::AppContext as _;
use greece_core::persistence::{Persist, PersistError};

#[derive(Default, greece_macros::Store, greece_macros::Persist)]
#[persist(key = "persist-test")]
struct PersistedStore {
    #[persist]
    optional: Option<String>,
    #[persist]
    count: usize,
    unmarked: String,
}

#[test]
fn snapshot_contains_only_marked_fields() {
    let store = PersistedStore {
        optional: Some("value".into()),
        count: 3,
        unmarked: "private".into(),
    };
    let snapshot = store.snapshot().unwrap();
    assert_eq!(snapshot["optional"], "value");
    assert_eq!(snapshot["count"], 3);
    assert!(snapshot.get("unmarked").is_none());
}

#[test]
fn restore_can_clear_an_optional_field_and_preserves_unmarked_fields() {
    let mut store = PersistedStore {
        optional: Some("old".into()),
        count: 1,
        unmarked: "keep".into(),
    };
    store
        .restore(serde_json::json!({ "optional": null, "count": 4 }))
        .unwrap();
    assert_eq!(store.optional, None);
    assert_eq!(store.count, 4);
    assert_eq!(store.unmarked, "keep");
}

#[test]
fn restore_keeps_defaults_for_missing_fields() {
    let mut store = PersistedStore {
        optional: Some("created".into()),
        count: 1,
        unmarked: "keep".into(),
    };
    store.restore(serde_json::json!({ "count": 7 })).unwrap();
    assert_eq!(store.optional.as_deref(), Some("created"));
    assert_eq!(store.count, 7);
}

#[test]
fn invalid_field_value_fails_before_any_assignment() {
    let mut store = PersistedStore {
        optional: Some("created".into()),
        count: 1,
        unmarked: "keep".into(),
    };
    let result = store.restore(serde_json::json!({
        "optional": null,
        "count": "bad"
    }));
    assert!(matches!(result, Err(PersistError::Damaged(_))));
    assert_eq!(store.optional.as_deref(), Some("created"));
    assert_eq!(store.count, 1);
}

#[test]
fn restore_ignores_fields_it_does_not_know() {
    let mut store = PersistedStore::default();
    store
        .restore(serde_json::json!({ "count": 2, "removed_later": [1, 2, 3] }))
        .unwrap();
    assert_eq!(store.count, 2);
}

#[test]
fn option_set_to_none_round_trips_as_none() {
    let saved = PersistedStore {
        optional: None,
        count: 5,
        unmarked: String::new(),
    }
    .snapshot()
    .unwrap();
    assert!(saved["optional"].is_null());

    let mut loaded = PersistedStore {
        optional: Some("stale".into()),
        ..PersistedStore::default()
    };
    loaded.restore(saved).unwrap();
    assert_eq!(loaded.optional, None);
    assert_eq!(loaded.count, 5);
}

#[test]
fn snapshot_then_restore_round_trips_marked_fields() {
    let saved = PersistedStore {
        optional: Some("x".into()),
        count: 9,
        unmarked: "not saved".into(),
    }
    .snapshot()
    .unwrap();
    let mut loaded = PersistedStore::default();
    loaded.restore(saved).unwrap();
    assert_eq!(loaded.optional.as_deref(), Some("x"));
    assert_eq!(loaded.count, 9);
    assert_eq!(loaded.unmarked, "");
}

fn upgrade(from: u32, data: serde_json::Value) -> Result<serde_json::Value, String> {
    if from == 0 {
        Err("too old".into())
    } else {
        Ok(data)
    }
}

#[derive(Default, greece_macros::Store, greece_macros::Persist)]
#[persist(key = "persist-migrate", version = 2, migrate = "upgrade")]
struct Migrated {
    #[persist]
    value: u8,
}

#[test]
fn migrate_error_uses_display_text() {
    let error = Migrated::migrate(0, serde_json::json!({})).unwrap_err();
    assert_eq!(error.to_string(), "migration failed: too old");
    assert!(Migrated::migrate(1, serde_json::json!({ "value": 1 })).is_ok());
}

#[derive(Default, greece_macros::Store, greece_macros::Persist)]
#[persist(key = "persist-secret")]
struct WithSecrets {
    #[persist]
    name: String,
    #[persist(secret)]
    token: String,
    #[persist(secret)]
    refresh: Option<String>,
}

#[test]
fn secret_fields_stay_out_of_the_json_and_go_through_the_secret_store() {
    use greece_core::persistence::{MemorySecrets, SecretStore};

    let store = WithSecrets {
        name: "n".into(),
        token: "t0k".into(),
        refresh: None,
    };
    let json = store.snapshot().unwrap();
    assert_eq!(json, serde_json::json!({ "name": "n" }));
    assert_eq!(
        WithSecrets::secrets()
            .iter()
            .map(|field| (field.name, field.optional))
            .collect::<Vec<_>>(),
        vec![("token", false), ("refresh", true)]
    );

    let vault = MemorySecrets::default();
    for (name, value) in store.take_secrets() {
        if let Some(value) = value {
            vault
                .set("app", &format!("{}/{name}", WithSecrets::KEY), &value)
                .unwrap();
        }
    }
    let mut loaded = WithSecrets {
        refresh: Some("old".into()),
        ..WithSecrets::default()
    };
    for field in WithSecrets::secrets() {
        let value = vault
            .get("app", &format!("{}/{}", WithSecrets::KEY, field.name))
            .unwrap();
        loaded.put_secret(field.name, value);
    }
    assert_eq!(loaded.token, "t0k");
    assert_eq!(loaded.refresh, None);
}
