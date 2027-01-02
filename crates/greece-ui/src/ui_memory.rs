//! Dependency-inversion seam for framework-owned UI state.

use gpui::{App, Global};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::rc::Rc;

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

    pub fn scoped(kind: &str, id: &str) -> Self {
        Self::new([kind, id])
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
