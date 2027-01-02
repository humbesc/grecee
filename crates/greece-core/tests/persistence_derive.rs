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
