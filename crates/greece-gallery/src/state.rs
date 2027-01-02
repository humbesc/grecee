//! Keyed demo state through the blocks `Scope` (design section 5).

use greece::gpui::{App, Context, ElementId, Entity, Window};
use greece::ui::blocks::{Scope, Slot};

/// The keyed entity of one demo under `id`. Call in render only.
pub fn keyed_state<T: 'static>(
    window: &mut Window,
    id: impl Into<ElementId>,
    cx: &mut App,
    init: impl FnOnce(&mut Window, &mut Context<T>) -> T,
) -> Entity<T> {
    Scope::new(&id.into()).slot(Slot::Part("demo"), window, cx, init)
}
