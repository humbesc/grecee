//! Keyed-state helpers: `Slot` and `Scope` (design section 5).
//!
//! State conventions:
//! 1. The value is controlled: anything the app may read or set is a prop with an `on_change`.
//! 2. Transient UI (hover, press, focus handle, scroll handle, channels, bounds) is keyed
//!    under a key made from the component id and a [`Slot`].
//! 3. `open` is both: `.open(bool)` is controlled, absent means keyed (`default_open`), and
//!    `on_open_change` fires in both modes (see `Disclosure`).
//! 4. Keyed state is acquired in render and the cloned handle moves into the handler.
//!    `Window::use_keyed_state` panics outside layout, prepaint and paint.
//! 5. Keyed state is reset by generation: anything a `Disclosure` hosts is keyed with
//!    [`Scope::fresh`] and the disclosure generation, so each opening starts clean.

use gpui::{App, Context, ElementId, Entity, SharedString, Window};

/// What a keyed entity is for. Replaces the ad hoc key names (`"focus"`, `"lane"`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Focus,
    Roving,
    Disclosure,
    Motion,
    Bounds,
    Press,
    Scroll,
    Selection,
    Part(&'static str),
}

impl Slot {
    /// The key suffix of this slot.
    fn name(self) -> SharedString {
        match self {
            Slot::Focus => "focus".into(),
            Slot::Roving => "roving".into(),
            Slot::Disclosure => "disclosure".into(),
            Slot::Motion => "motion".into(),
            Slot::Bounds => "bounds".into(),
            Slot::Press => "press".into(),
            Slot::Scroll => "scroll".into(),
            Slot::Selection => "selection".into(),
            Slot::Part(name) => format!("part-{name}").into(),
        }
    }
}

/// A component id plus the generation its keyed state belongs to.
#[derive(Clone, Debug)]
pub struct Scope {
    id: ElementId,
    generation: u32,
}

impl Scope {
    /// A scope for `id`, generation 0.
    pub fn new(id: &ElementId) -> Self {
        Self { id: id.clone(), generation: 0 }
    }

    /// The same scope for another generation: every slot gets a new entity.
    pub fn fresh(mut self, generation: u32) -> Self {
        self.generation = generation;
        self
    }

    /// The key of `slot` in this scope. Different slots, ids or generations never collide.
    pub fn key(&self, slot: Slot) -> ElementId {
        let name = slot.name();
        let name: SharedString = if self.generation == 0 {
            name
        } else {
            format!("{name}@{}", self.generation).into()
        };
        (self.id.clone(), name).into()
    }

    /// The keyed entity of `slot`. Call in render only, then hand the entity to handlers.
    pub fn slot<T: 'static>(
        &self,
        slot: Slot,
        window: &mut Window,
        cx: &mut App,
        init: impl FnOnce(&mut Window, &mut Context<T>) -> T,
    ) -> Entity<T> {
        #[allow(clippy::disallowed_methods)]
        window.use_keyed_state(self.key(slot), cx, init)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_differ_by_slot_id_and_generation() {
        let a = Scope::new(&"a".into());
        assert_ne!(a.key(Slot::Focus), a.key(Slot::Roving));
        assert_ne!(a.key(Slot::Focus), Scope::new(&"b".into()).key(Slot::Focus));
        assert_ne!(a.key(Slot::Focus), a.clone().fresh(1).key(Slot::Focus));
        assert_ne!(a.clone().fresh(1).key(Slot::Focus), a.clone().fresh(2).key(Slot::Focus));
        assert_eq!(a.key(Slot::Part("x")), a.key(Slot::Part("x")));
        assert_ne!(a.key(Slot::Part("x")), a.key(Slot::Part("y")));
    }
}
