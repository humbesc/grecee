//! Blocks pointer events from reaching what is behind it.
//!
//! Responsibility: an element with a fixed id whose hitbox swallows mouse
//! events. It has no role and no label: it is not an interactive control, so
//! assistive technology never sees it.
//!
//! ```ignore
//! Occluder::new("modal-shield").absolute().size_full()
//! ```

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Div, ElementId, Interactivity, Stateful, StyleRefinement, Window, div,
};

/// A box that stops pointer events reaching elements painted behind it.
#[derive(IntoElement)]
pub struct Occluder {
    base: Stateful<Div>,
}

impl Occluder {
    /// Creates an occluder with a stable id.
    #[track_caller]
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            base: div().id(id).occlude(),
        }
    }
}

impl Styled for Occluder {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl InteractiveElement for Occluder {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for Occluder {}

impl ParentElement for Occluder {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.base.extend(elements);
    }
}

impl RenderOnce for Occluder {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        self.base
    }
}
