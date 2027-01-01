//! Level `control`: identity, role, name, focus, state layers and the one
//! hover listener (design 2.5, D13).

use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Div, ElementId, FocusHandle, HoverListenerMode, IsEmpty, Refineable, Role, SharedString,
    Stateful, Window, prelude::*,
};

use super::frame::{Frame, FrameData};
use crate::blocks::visual::FocusRing;
use crate::components::StateStyle;
use crate::interactive::{Interaction, interactive, with_hover};
use crate::msg::Msg;
use crate::theme::ThemeContextExt;

/// `Fn(hovered, window, app)`. Same shape as the callback Menu already uses.
pub type HoverCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Whether hover survives keyboard input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HoverMode {
    /// gpui `InputModalityAware`: a key press clears hover until the mouse moves.
    #[default]
    Pointer,
    /// gpui `InputModalityIndependent`: hover keeps reporting after keyboard input.
    Always,
}

/// How a control takes part in tab order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabStop {
    /// A normal tab stop.
    #[default]
    Own,
    /// A roving block decides whether this is the one tab stop.
    /// shortcut: treated as `Own` until the Roving block lands (phase 2/5).
    Roving {
        /// Position in the roving set.
        index: usize,
    },
    /// A part that never takes focus.
    Skip,
}

/// Data every Control carries.
#[derive(Clone)]
pub struct ControlData {
    /// The frame level.
    pub frame: FrameData,
    /// Stable id. Children get [`ControlData::child_id`].
    pub id: ElementId,
    /// Accessibility role.
    pub role: Role,
    /// Accessible name.
    pub name: Option<Msg>,
    /// Whether the control is disabled.
    pub disabled: bool,
    /// Caller-owned focus handle.
    pub focus: Option<FocusHandle>,
    /// Create a keyed focus handle when `focus` is `None`.
    pub own_focus: bool,
    /// Tab order.
    pub tab_stop: TabStop,
    /// Caller overlay of state styles.
    pub states: StateStyle,
    /// Draw the focus ring. Default true.
    pub ring: bool,
    /// Subscribers of the one hover listener, in subscription order.
    pub hover: Vec<HoverCb>,
    /// Keyboard-suppressed hover or not.
    pub hover_mode: HoverMode,
    /// Re-render the owning view on every hover change. An animating
    /// component sets it; without it a hover change costs no frame.
    pub hover_repaint: bool,
}

impl AsMut<FrameData> for ControlData {
    fn as_mut(&mut self) -> &mut FrameData {
        &mut self.frame
    }
}

impl AsMut<ControlData> for ControlData {
    fn as_mut(&mut self) -> &mut ControlData {
        self
    }
}

impl ControlData {
    /// A control with the given id and role, ring on, everything else default.
    pub fn new(id: impl Into<ElementId>, role: Role) -> Self {
        Self {
            frame: FrameData::default(),
            id: id.into(),
            role,
            name: None,
            disabled: false,
            focus: None,
            own_focus: false,
            tab_stop: TabStop::default(),
            states: StateStyle::new(),
            ring: true,
            hover: Vec::new(),
            hover_mode: HoverMode::default(),
            hover_repaint: false,
        }
    }

    /// Id of a named part of this control.
    pub fn child_id(&self, part: &'static str) -> ElementId {
        ElementId::NamedChild(Arc::new(self.id.clone()), part.into())
    }

    /// Wires id, accessibility, focus or tab stop, ring, state layers and the
    /// one hover listener onto `base`. Call once, in render.
    pub fn wire(&mut self, base: Div, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let focus = self.resolve_focus(window, cx);
        let owner = window.current_view();
        let theme = cx.theme();
        let base = self.frame.paint(base, theme, cx);
        let label: SharedString = self.name.as_ref().map(Msg::resolve).unwrap_or_default();
        let mut element = interactive(
            base,
            Interaction {
                id: self.id.clone(),
                role: self.role,
                label,
                disabled: self.disabled,
                focus,
                focusable: self.tab_stop != TabStop::Skip,
            },
        );
        if self.ring {
            element = FocusRing::apply(element, theme);
        }
        element = apply_states(element, &self.states, self.disabled);

        let subscribers = std::mem::take(&mut self.hover);
        if subscribers.is_empty() && !self.hover_repaint {
            return element;
        }
        let repaint = self.hover_repaint;
        let mode = match self.hover_mode {
            HoverMode::Pointer => HoverListenerMode::InputModalityAware,
            HoverMode::Always => HoverListenerMode::InputModalityIndependent,
        };
        // The handler runs outside a draw phase: no `request_animation_frame`
        // and no `current_view` here, only `notify` on the view captured above.
        with_hover(element, mode, move |hovered, window, cx| {
            for subscriber in &subscribers {
                subscriber(hovered, window, cx);
            }
            if repaint {
                cx.notify(owner);
            }
        })
    }

    #[allow(clippy::disallowed_methods)] // shortcut: blocks::state lands in phase 2 (O1); this is render.
    fn resolve_focus(&self, window: &mut Window, cx: &mut App) -> Option<FocusHandle> {
        if let Some(handle) = &self.focus {
            return Some(handle.clone());
        }
        self.own_focus.then(|| {
            window
                .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        })
    }
}

/// Same rule as `components::style::apply_state_style`: default first, then
/// hover and pressed, or the disabled layer alone.
/// shortcut: copy, because that module is private to `components` and
/// `components/mod.rs` is frozen. REQUEST: re-export `apply_state_style`, then
/// delete this copy (phase 7).
fn apply_states(mut element: Stateful<Div>, states: &StateStyle, disabled: bool) -> Stateful<Div> {
    let [default, hover, pressed, off] = states.ordered_layers().map(Clone::clone);
    element.style().refine(&default);
    if disabled {
        element.style().refine(&off);
        return element;
    }
    if !hover.is_empty() {
        element = element.hover(move |mut style| {
            style.refine(&hover);
            style
        });
    }
    if !pressed.is_empty() {
        element = element.active(move |mut style| {
            style.refine(&pressed);
            style
        });
    }
    element
}

/// Builders of the control level. Implemented by `#[derive(Block)]`.
pub trait Control: Frame {
    /// Accessor to the control data.
    fn control_mut(&mut self) -> &mut ControlData;

    /// Sets whether the control is disabled.
    fn disabled(mut self, disabled: bool) -> Self {
        self.control_mut().disabled = disabled;
        self
    }

    /// Sets the accessible name. A `&'static str` is a message key.
    fn aria_label(mut self, label: impl Into<Msg>) -> Self {
        self.control_mut().name = Some(label.into());
        self
    }

    /// Tracks a caller-owned focus handle.
    fn focus_handle(mut self, handle: &FocusHandle) -> Self {
        self.control_mut().focus = Some(handle.clone());
        self
    }

    /// Adds semantic state styling on top of the active theme.
    fn style(mut self, style: impl Into<StateStyle>) -> Self {
        self.control_mut().states = style.into();
        self
    }

    /// Sets the tab order.
    fn tab_stop(mut self, stop: TabStop) -> Self {
        self.control_mut().tab_stop = stop;
        self
    }

    /// Subscribes to hover. Many subscribers are allowed: `wire` installs one
    /// gpui listener that calls all of them.
    fn on_hover(mut self, cb: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.control_mut().hover.push(Rc::new(cb));
        self
    }

    /// Keeps reporting hover after keyboard input.
    fn hover_always(mut self) -> Self {
        self.control_mut().hover_mode = HoverMode::Always;
        self
    }
}
