//! Accessibility helpers.
//!
//! GPUI exposes the accessibility primitives directly, but applications should
//! not need to remember the element-id and ARIA conventions. These helpers
//! centralize stable compound ids, list semantics, and focus fallback.

use std::sync::Arc;

use gpui::{
    App, ElementId, FocusHandle, InteractiveElement, Role, SharedString, Stateful,
    StatefulInteractiveElement, Window,
};

/// Builds a stable compound element id from a kind and a stable item id.
///
/// Unlike a row index, this id stays attached to the same logical item when a
/// list is reordered or filtered.
pub fn compound_id(
    kind: impl Into<SharedString>,
    stable_item_id: impl Into<SharedString>,
) -> ElementId {
    let kind = ElementId::Name(kind.into());
    ElementId::NamedChild(Arc::new(kind), stable_item_id.into())
}

/// Builds the externally visible accessibility id for a compound item id.
pub fn compound_accessibility_id(
    kind: impl Into<SharedString>,
    stable_item_id: impl Into<SharedString>,
) -> SharedString {
    let kind = kind.into();
    let stable_item_id = stable_item_id.into();
    format!("{kind}/{stable_item_id}").into()
}

/// Adds list-item semantics and stable compound identity to an element.
///
/// `index` is zero-based; the accessibility tree receives a one-based
/// `aria_position_in_set`, matching WAI-ARIA.
pub fn list_item<E>(
    element: E,
    kind: impl Into<SharedString>,
    stable_item_id: impl Into<SharedString>,
    index: usize,
    size: usize,
) -> Stateful<E>
where
    E: InteractiveElement + gpui::Element,
{
    let kind = kind.into();
    let stable_item_id = stable_item_id.into();
    let id = compound_id(kind.clone(), stable_item_id.clone());
    let accessibility_id = compound_accessibility_id(kind, stable_item_id);

    element
        .id(id)
        .accessibility_id(accessibility_id)
        .role(Role::ListItem)
        .aria_position_in_set(index.saturating_add(1))
        .aria_size_of_set(size)
}

/// Marks an element as an ARIA list container.
pub fn list_container<E>(
    element: E,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    size: usize,
) -> Stateful<E>
where
    E: InteractiveElement + gpui::Element,
{
    element
        .id(id)
        .role(Role::List)
        .aria_label(label)
        .aria_size_of_set(size)
}

/// Holds the stable kind and size shared by all items in a list.
#[derive(Clone, Debug)]
pub struct A11yList {
    kind: SharedString,
    size: usize,
}

impl A11yList {
    /// Creates list metadata for `size` items.
    pub fn new(kind: impl Into<SharedString>, size: usize) -> Self {
        Self {
            kind: kind.into(),
            size,
        }
    }

    /// Returns the stable compound element id for one item.
    pub fn item_id(&self, stable_item_id: impl Into<SharedString>) -> ElementId {
        compound_id(self.kind.clone(), stable_item_id)
    }

    /// Applies list-item semantics to one item.
    pub fn item<E>(
        &self,
        element: E,
        stable_item_id: impl Into<SharedString>,
        index: usize,
    ) -> Stateful<E>
    where
        E: InteractiveElement + gpui::Element,
    {
        list_item(element, self.kind.clone(), stable_item_id, index, self.size)
    }
}

/// Alias for [`A11yList`].
pub type ListA11y = A11yList;

/// Moves focus to `fallback` if `primary` is no longer rendered.
pub fn focus_or_fallback(
    window: &mut Window,
    primary: &FocusHandle,
    fallback: &FocusHandle,
    cx: &mut App,
) {
    if primary.is_rendered(window) {
        window.focus(primary, cx);
    } else {
        window.focus(fallback, cx);
    }
}

/// Extension helpers for semantic list items.
pub trait A11yListItemExt: StatefulInteractiveElement + Sized {
    /// Sets the one-based ARIA position and total set size on an already
    /// identified list item.
    fn list_position(self, position: usize, size: usize) -> Self {
        self.aria_position_in_set(position).aria_size_of_set(size)
    }
}

impl<T: StatefulInteractiveElement> A11yListItemExt for T {}
