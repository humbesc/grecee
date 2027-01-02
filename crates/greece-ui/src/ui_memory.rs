//! Dependency-inversion seam for framework-owned UI state.

use gpui::{App, Global};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

thread_local! {
    static ACTIVE: RefCell<Option<Rc<str>>> = const { RefCell::new(None) };
}

/// The screen whose `render` is running now (main thread), set by `UiScope`.
pub struct ActiveScreen;

impl ActiveScreen {
    pub fn current() -> Option<Rc<str>> {
        ACTIVE.with(|a| a.borrow().clone())
    }
}

/// Guard: sets the active screen name; drop restores the previous one.
#[must_use = "the scope ends when the guard is dropped"]
pub struct UiScope {
    previous: Option<Rc<str>>,
}

impl UiScope {
    pub fn enter(name: &str) -> Self {
        let previous = ACTIVE.with(|a| a.replace(Some(Rc::from(name))));
        Self { previous }
    }
}

impl Drop for UiScope {
    fn drop(&mut self) {
        ACTIVE.with(|a| *a.borrow_mut() = self.previous.take());
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UiKey(pub String);

impl UiKey {
    pub fn new(segments: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        let joined = segments
            .into_iter()
            .map(|segment| escape_segment(segment.as_ref()))
            .collect::<Vec<_>>()
            .join("/");
        Self(joined)
    }

    /// Key for a component fact: `screen/<name>/<kind>/<id>` inside a
    /// `UiScope`, `app/<kind>/<id>` outside one (6.4).
    pub fn scoped(kind: &str, id: &str) -> Self {
        match ActiveScreen::current() {
            Some(name) => Self::new(["screen", &name, kind, id]),
            None => Self::new(["app", kind, id]),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn escape_segment(segment: &str) -> String {
    segment.replace('%', "%25").replace('/', "%2f")
}

pub trait UiMemory: 'static {
    fn recall(&self, key: &UiKey, cx: &App) -> Option<serde_json::Value>;
    fn remember(&self, key: &UiKey, value: serde_json::Value, cx: &mut App);
    fn forget(&self, key: &UiKey, cx: &mut App);
}

#[derive(Clone)]
pub struct UiMemoryHandle(pub Rc<dyn UiMemory>);

impl Global for UiMemoryHandle {}

pub fn recall<T: DeserializeOwned>(key: &UiKey, cx: &App) -> Option<T> {
    let handle = cx.try_global::<UiMemoryHandle>()?;
    serde_json::from_value(handle.0.recall(key, cx)?).ok()
}

pub fn remember<T: Serialize>(key: &UiKey, value: &T, cx: &mut App) {
    if let Some(handle) = cx.try_global::<UiMemoryHandle>().cloned() {
        if let Ok(value) = serde_json::to_value(value) {
            handle.0.remember(key, value, cx);
        }
    }
}

pub fn forget(key: &UiKey, cx: &mut App) {
    if let Some(handle) = cx.try_global::<UiMemoryHandle>().cloned() {
        handle.0.forget(key, cx);
    }
}

/// In-memory `UiMemory` for tests: a second implementer of the trait.
#[derive(Default)]
pub struct FakeMemory {
    facts: RefCell<HashMap<String, serde_json::Value>>,
}

impl FakeMemory {
    pub fn new() -> Rc<Self> {
        Rc::new(Self::default())
    }

    /// Make this the installed memory.
    pub fn install(self: &Rc<Self>, cx: &mut App) {
        cx.set_global(UiMemoryHandle(self.clone()));
    }

    pub fn len(&self) -> usize {
        self.facts.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.facts.borrow().is_empty()
    }
}

impl UiMemory for FakeMemory {
    fn recall(&self, key: &UiKey, _cx: &App) -> Option<serde_json::Value> {
        self.facts.borrow().get(key.as_str()).cloned()
    }

    fn remember(&self, key: &UiKey, value: serde_json::Value, _cx: &mut App) {
        self.facts.borrow_mut().insert(key.0.clone(), value);
    }

    fn forget(&self, key: &UiKey, _cx: &mut App) {
        self.facts.borrow_mut().remove(key.as_str());
    }
}
