//! Level `control`: identity, role, name, focus, state layers and the one
//! hover listener (design 2.5, D13).

use std::rc::Rc;
use std::sync::Arc;

use gpui::{InteractiveElement as _,
    App, Div, ElementId, Entity, EntityId, FocusHandle, HoverListenerMode, MouseButton, Role,
    SharedString, Stateful, Window,
};

use super::frame::{Frame, FrameData};
use gpui::IsEmpty as _;
use crate::blocks::motion::Animator;
use crate::blocks::state::{Scope, Slot};
use crate::blocks::visual::FocusRing;
use crate::components::{StateStyle, apply_animated_state_style, apply_state_style};
use crate::interactive::{Interaction, interactive, with_hover};
use crate::msg::Msg;
use crate::theme::{Intent, ThemeContextExt};

/// `Fn(hovered, window, app)`. Same shape as the callback Menu already uses.
pub type HoverCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Press or release: the flag, the Press target, then a re-render of the owner
/// (its render advances the channel and asks for frames, never this handler).
fn set_pressed(flag: &Entity<bool>, animator: &Entity<Animator>, down: bool, owner: EntityId, cx: &mut App) {
    flag.update(cx, |p, _| *p = down);
    animator.update(cx, |a, _| a.set(Intent::Press, if down { 1.0 } else { 0.0 }));
    cx.notify(owner);
}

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
        // Hover and press animation (design 6.5): only for an enabled control whose
        // set has the intent and whose style layer changes. Otherwise gpui's native
        // `.hover()` / `.active()` stay and a hover change costs no frame.
        let transitions = &self.frame.transitions;
        let hover_on = transitions.has(Intent::Hover) && !self.disabled && !self.states.hover.is_empty();
        let press_on = transitions.has(Intent::Press) && !self.disabled && !self.states.pressed.is_empty();
        let motion = (hover_on || press_on).then(|| {
            let scope = Scope::new(&self.id);
            let hovered = scope.slot(Slot::Part("hovered"), window, cx, |_, _| false);
            let pressed = scope.slot(Slot::Press, window, cx, |_, _| false);
            let (is_hovered, is_pressed) = (*hovered.read(cx), *pressed.read(cx));
            let rest = move |intent| match intent {
                Intent::Hover if is_hovered => 1.0,
                Intent::Press if is_pressed => 1.0,
                _ => 0.0,
            };
            let animator = Animator::get(&scope, transitions, rest, window, cx);
            (hovered, pressed, animator)
        });
        let amounts = motion.as_ref().and_then(|(_, _, animator)| {
            let animator = animator.as_ref()?;
            Some(animator.update(cx, |a, cx| {
                a.tick(window, cx);
                (
                    (hover_on && a.drives(Intent::Hover)).then(|| a.amount(Intent::Hover)),
                    (press_on && a.drives(Intent::Press)).then(|| a.amount(Intent::Press)),
                )
            }))
        });
        let (hover_amount, press_amount) = amounts.unwrap_or((None, None));
        element = if hover_amount.is_some() || press_amount.is_some() {
            apply_animated_state_style(element, &self.states, self.disabled, hover_amount, press_amount)
        } else {
            apply_state_style(element, &self.states, self.disabled)
        };
        let animated = motion.as_ref().and_then(|(hovered, pressed, animator)| {
            let animator = animator.clone()?;
            Some((hovered.clone(), pressed.clone(), animator, hover_amount.is_some(), press_amount.is_some()))
        });
        if let Some((_, pressed, animator, _, true)) = animated.clone() {
            let (down_pressed, down_animator) = (pressed.clone(), animator.clone());
            element = element
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    set_pressed(&down_pressed, &down_animator, true, owner, cx);
                })
                .on_mouse_up(MouseButton::Left, {
                    let (pressed, animator) = (pressed.clone(), animator.clone());
                    move |_, _, cx| set_pressed(&pressed, &animator, false, owner, cx)
                })
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    set_pressed(&pressed, &animator, false, owner, cx);
                });
        }

        let subscribers = std::mem::take(&mut self.hover);
        let hover_animated = animated.as_ref().is_some_and(|a| a.4);
        if subscribers.is_empty() && !self.hover_repaint && !hover_animated {
            return element;
        }
        let repaint = self.hover_repaint || hover_animated;
        let mode = match self.hover_mode {
            HoverMode::Pointer => HoverListenerMode::InputModalityAware,
            HoverMode::Always => HoverListenerMode::InputModalityIndependent,
        };
        // The handler runs outside a draw phase: no `request_animation_frame`
        // and no `current_view` here, only `notify` on the view captured above.
        with_hover(element, mode, move |hovered, window, cx| {
            if let Some((flag, _, animator, true, _)) = &animated {
                flag.update(cx, |h, _| *h = hovered);
                animator.update(cx, |a, _| a.set(Intent::Hover, if hovered { 1.0 } else { 0.0 }));
            }
            for subscriber in &subscribers {
                subscriber(hovered, window, cx);
            }
            if repaint {
                cx.notify(owner);
            }
        })
    }

    /// The focus handle of this control: the caller's, or the keyed one when
    /// `own_focus` is set. `None` when neither. Call in render; `wire` uses it too.
    pub fn focus_handle(&self, window: &mut Window, cx: &mut App) -> Option<FocusHandle> {
        self.resolve_focus(window, cx)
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
