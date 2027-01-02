//! Keyboard focus trapping.
//!
//! Responsibility: keep Tab and Shift-Tab inside a set of focus handles.

use std::rc::Rc;

use gpui::prelude::*;
use crate::blocks::behavior::Dismiss;
use gpui::{AnyElement, App, ElementId, FocusHandle, IntoElement, Window, div};

type EscapeFn = Rc<dyn Fn(&mut Window, &mut App)>;

/// A container that cycles Tab and Shift-Tab through an explicit set of focus
/// handles.
///
/// Register the same handles on the children (for example with
/// [`crate::Button::focus_handle`]) and on the trap. The trap stops at its
/// boundary and wraps instead of allowing focus to escape to the rest of the
/// window.
#[derive(IntoElement)]
pub struct FocusTrap {
    id: ElementId,
    children: Vec<AnyElement>,
    tab_stops: Vec<FocusHandle>,
    active: bool,
    on_escape: Option<EscapeFn>,
}

impl FocusTrap {
    /// Creates a focus trap with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            children: Vec::new(),
            tab_stops: Vec::new(),
            active: true,
            on_escape: None,
        }
    }

    /// Creates a focus trap with a stable id and an initial set of tab stops.
    pub fn with_tab_stops(
        id: impl Into<ElementId>,
        tab_stops: impl IntoIterator<Item = FocusHandle>,
    ) -> Self {
        Self::new(id).tab_stops(tab_stops)
    }

    /// Adds a child element.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    /// Adds multiple child elements.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.children
            .extend(children.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// Adds one focus handle to the trap's tab order.
    pub fn tab_stop(mut self, tab_stop: FocusHandle) -> Self {
        self.tab_stops.push(tab_stop);
        self
    }

    /// Replaces the trap's tab order.
    pub fn tab_stops(mut self, tab_stops: impl IntoIterator<Item = FocusHandle>) -> Self {
        self.tab_stops = tab_stops.into_iter().collect();
        self
    }

    /// Enables or disables trapping while leaving the children rendered.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Registers an Escape handler. Escape is otherwise left to bubble.
    pub fn on_escape(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_escape = Some(Rc::new(handler));
        self
    }

    /// Focuses the first registered tab stop.
    pub fn focus_first(&self, window: &mut Window, cx: &mut App) {
        if let Some(first) = self.tab_stops.first() {
            window.focus(first, cx);
        }
    }

    /// Focuses the last registered tab stop.
    pub fn focus_last(&self, window: &mut Window, cx: &mut App) {
        if let Some(last) = self.tab_stops.last() {
            window.focus(last, cx);
        }
    }
}

impl RenderOnce for FocusTrap {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut element = div().id(self.id).flex().flex_col();

        if self.active && !self.tab_stops.is_empty() {
            let tab_stops = self.tab_stops.clone();
            if let Some(on_escape) = self.on_escape.clone() {
                // Escape only: the trap has no outside or scrim of its own.
                let dismiss = Dismiss { outside: false, scrim: false, ..Dismiss::default() };
                element = dismiss.attach(element, Rc::new(move |_, window, cx| on_escape(window, cx)));
            }
            element = element.on_key_down(move |event, window, cx| {
                if event.keystroke.key != "tab" {
                    return;
                }

                cx.stop_propagation();
                let forward = !event.keystroke.modifiers.shift;
                let focused = window.focused(cx);
                let current = focused
                    .as_ref()
                    .and_then(|focused| tab_stops.iter().position(|stop| stop == focused));
                let next = match (current, forward) {
                    (Some(index), true) => (index + 1) % tab_stops.len(),
                    (Some(index), false) => (index + tab_stops.len() - 1) % tab_stops.len(),
                    (None, true) => 0,
                    (None, false) => tab_stops.len() - 1,
                };
                window.focus(&tab_stops[next], cx);
            });
        }

        element.children(self.children)
    }
}
