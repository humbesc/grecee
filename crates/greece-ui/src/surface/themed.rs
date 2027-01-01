//! Draws a child with another theme installed.
//!
//! Responsibility: swap the active `ThemeState` for the duration of the
//! child's layout, prepaint and paint, then put the window's own back.
//! Whatever reads `cx.theme()` in that span sees the given theme. Deferred
//! elements and tooltips draw after the wrapper lets go, so they see the
//! window's theme.
//!
//! ```ignore
//! Themed::new(Theme::dark(), card)
//! ```

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    Pixels, Window,
};

use crate::theme::{Theme, ThemeState};

/// A subtree that keeps its own colors while the window wears others.
pub struct Themed {
    theme: Theme,
    child: AnyElement,
}

impl Themed {
    /// Draws `child` in `theme`.
    pub fn new(theme: Theme, child: impl IntoElement) -> Self {
        Self {
            theme,
            child: child.into_any_element(),
        }
    }
}

impl Element for Themed {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let child = &mut self.child;
        let layout = wearing(&self.theme, cx, |cx| child.request_layout(window, cx));
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        wearing(&self.theme, cx, |cx| child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        wearing(&self.theme, cx, |cx| child.paint(window, cx));
    }
}

/// Runs `f` with `theme` as the active theme and restores the previous state
/// afterwards, including the case where none was registered.
fn wearing<R>(theme: &Theme, cx: &mut App, f: impl FnOnce(&mut App) -> R) -> R {
    let worn = cx.try_global::<ThemeState>().cloned();
    let mut state = worn
        .clone()
        .unwrap_or_else(|| ThemeState::new(theme.clone()));
    state.theme = theme.clone();
    cx.set_global(state);
    let result = f(cx);
    match worn {
        Some(state) => cx.set_global(state),
        None => {
            cx.remove_global::<ThemeState>();
        }
    }
    result
}
