use super::{Persist, PersistDef, PersistError, Scope};
use crate::store::{Store, StoreEntity};
use gpui::{App, AppContext, Entity};
use greece_ui::ui_memory::{UiKey, UiMemory, UiMemoryHandle};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Default)]
pub struct UiState {
    facts: BTreeMap<String, Value>,
}

impl Store for UiState {
    fn create(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self::default())
    }

    fn install(_cx: &mut App, _entity: Entity<Self>) {}
}

impl Persist for UiState {
    const KEY: &'static str = "ui";
    const VERSION: u32 = 1;
    const SCOPE: Scope = Scope::App;
    const STORAGE: &'static str = "default";

    fn snapshot(&self) -> Result<Value, PersistError> {
        let facts: Map<String, Value> = self
            .facts
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        Ok(Value::Object(facts))
    }

    fn restore(&mut self, data: Value) -> Result<(), PersistError> {
        let Value::Object(facts) = data else {
            return Err(PersistError::Damaged(
                "UI state must be a JSON object".into(),
            ));
        };
        self.facts = facts.into_iter().collect();
        Ok(())
    }
}

struct UiStateMemory(Entity<UiState>);

impl UiMemory for UiStateMemory {
    fn recall(&self, key: &UiKey, cx: &App) -> Option<Value> {
        self.0.read(cx).facts.get(key.as_str()).cloned()
    }

    fn remember(&self, key: &UiKey, value: Value, cx: &mut App) {
        let key = key.as_str().to_string();
        self.0.update(cx, |state, cx| {
            if state.facts.get(&key) != Some(&value) {
                state.facts.insert(key, value);
                cx.notify();
            }
        });
    }

    fn forget(&self, key: &UiKey, cx: &mut App) {
        self.0.update(cx, |state, cx| {
            if state.facts.remove(key.as_str()).is_some() {
                cx.notify();
            }
        });
    }
}

pub fn store_def() -> crate::store::StoreDef {
    let mut def = UiState::store_def();
    def.persist = Some(PersistDef::of::<UiState>(UiState::STORAGE));
    def
}

pub fn install(cx: &mut App) {
    let entity = cx.global::<StoreEntity<UiState>>().entity.clone();
    cx.set_global(UiMemoryHandle(Rc::new(UiStateMemory(entity))));
}
