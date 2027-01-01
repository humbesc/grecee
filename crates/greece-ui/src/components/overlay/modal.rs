//! A centered dialog with a scrim.
//!
//! Responsibility: draw a modal dialog (scrim, card, title, body,
//! footer) and turn Escape and scrim clicks into a dismiss request. Whether
//! the dialog is open is the caller's state: a host entity implements
//! `greece::overlay::Overlay` (`greece-core`, which this crate does not
//! import) and draws a `Modal` while `open` is true.
//!
//! Layer: `scrim` for the backdrop and `popover` for the card (section 7.3).
//! The modal fills its nearest positioned ancestor (the window root when
//! mounted as an overlay).
//!
//! Keyboard: `Escape` dismisses (when allowed), `Tab` and `Shift-Tab` cycle
//! through the tab stops given with [`Modal::tab_stop`] and never leave the
//! dialog. Focus goes to [`Modal::initial_focus`] when nothing inside the
//! dialog is focused, and to [`Modal::return_focus`] when it is dismissed.
//!
//! Motion: the caller owns a [`crate::motion::Presence`] and passes its
//! opacity to [`Modal::opacity`]; reduced motion is handled there.
//!
//! ```ignore
//! Modal::new("confirm", Msg::key("app-confirm-title"))
//!     .child(Msg::key("app-confirm-body").resolve())
//!     .action(Button::new("ok", "OK"))
//!     .on_dismiss(|_, _| {})
//! ```

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, MouseButton, Role, SharedString, Window, div, px,
};

use crate::msg::Msg;
use crate::surface::{Glass as _, Occluder};
use crate::theme::ThemeContextExt as _;

use super::FocusTrap;

/// Card width of [`ModalSize::Small`], in unscaled pixels.
const SMALL_WIDTH: f32 = 360.0;
/// Card width of [`ModalSize::Medium`], in unscaled pixels.
const MEDIUM_WIDTH: f32 = 480.0;
/// Card width of [`ModalSize::Large`], in unscaled pixels.
const LARGE_WIDTH: f32 = 640.0;

/// Width of the dialog card.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ModalSize {
    /// A short question or confirmation.
    Small,
    /// The usual dialog.
    #[default]
    Medium,
    /// A form or a long text.
    Large,
}

impl ModalSize {
    /// Card width in unscaled pixels.
    pub fn width(self) -> f32 {
        match self {
            Self::Small => SMALL_WIDTH,
            Self::Medium => MEDIUM_WIDTH,
            Self::Large => LARGE_WIDTH,
        }
    }
}

/// What asked the dialog to close.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DismissSource {
    /// The Escape key.
    Escape,
    /// A click on the scrim outside the card.
    Scrim,
}

/// Which sources may dismiss a modal. Both are allowed by default.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DismissPolicy {
    /// Escape dismisses.
    pub escape: bool,
    /// A scrim click dismisses.
    pub scrim: bool,
}

impl Default for DismissPolicy {
    fn default() -> Self {
        Self {
            escape: true,
            scrim: true,
        }
    }
}

impl DismissPolicy {
    /// Whether `source` may dismiss the dialog.
    pub fn allows(self, source: DismissSource) -> bool {
        match source {
            DismissSource::Escape => self.escape,
            DismissSource::Scrim => self.scrim,
        }
    }
}

/// Id of a named part of the modal, stable across frames.
fn part(id: &ElementId, name: &'static str) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.into())
}

type DismissHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A centered dialog with a scrim, title, body and footer actions.
#[derive(IntoElement)]
pub struct Modal {
    id: ElementId,
    title: Msg,
    body: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    size: ModalSize,
    policy: DismissPolicy,
    alert: bool,
    opacity: f32,
    tab_stops: Vec<FocusHandle>,
    initial_focus: Option<FocusHandle>,
    return_focus: Option<FocusHandle>,
    on_dismiss: Option<DismissHandler>,
}

impl Modal {
    /// Creates a modal with a stable id and a title.
    pub fn new(id: impl Into<ElementId>, title: impl Into<Msg>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            body: Vec::new(),
            actions: Vec::new(),
            size: ModalSize::default(),
            policy: DismissPolicy::default(),
            alert: false,
            opacity: 1.0,
            tab_stops: Vec::new(),
            initial_focus: None,
            return_focus: None,
            on_dismiss: None,
        }
    }

    /// Adds a body element.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.body.push(child.into_any_element());
        self
    }

    /// Adds a footer action, usually a button. Actions sit at the trailing end.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Sets the card width.
    pub fn size(mut self, size: ModalSize) -> Self {
        self.size = size;
        self
    }

    /// Sets whether Escape dismisses.
    pub fn dismiss_on_escape(mut self, allow: bool) -> Self {
        self.policy.escape = allow;
        self
    }

    /// Sets whether a click on the scrim dismisses.
    pub fn dismiss_on_scrim(mut self, allow: bool) -> Self {
        self.policy.scrim = allow;
        self
    }

    /// Announces the dialog as an alert dialog (it needs an answer).
    pub fn alert(mut self, alert: bool) -> Self {
        self.alert = alert;
        self
    }

    /// Sets the opacity of the whole modal, 0 to 1. Feed it from a `Presence`.
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity.clamp(0.0, 1.0);
        self
    }

    /// Adds a focus handle to the Tab order. Register the same handle on the
    /// control inside the dialog.
    pub fn tab_stop(mut self, stop: FocusHandle) -> Self {
        self.tab_stops.push(stop);
        self
    }

    /// Focuses `handle` when nothing inside the dialog has focus.
    pub fn initial_focus(mut self, handle: &FocusHandle) -> Self {
        self.initial_focus = Some(handle.clone());
        self
    }

    /// Focuses `handle` (normally the opener) when the dialog is dismissed.
    pub fn return_focus(mut self, handle: &FocusHandle) -> Self {
        self.return_focus = Some(handle.clone());
        self
    }

    /// Registers the handler called when Escape or the scrim asks to close.
    pub fn on_dismiss(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    /// Gives focus to [`Modal::initial_focus`] unless focus is already inside.
    fn claim_focus(&self, window: &mut Window, cx: &mut App) {
        let Some(initial) = &self.initial_focus else {
            return;
        };
        let inside = self
            .tab_stops
            .iter()
            .chain(std::iter::once(initial))
            .any(|handle| handle.contains_focused(window, cx));
        if !inside {
            window.focus(initial, cx);
        }
    }

    /// A function that runs a dismissal from `source`, or `None` when the
    /// policy or the missing handler means it does nothing.
    fn dismisser(&self, source: DismissSource) -> Option<impl Fn(&mut Window, &mut App) + 'static> {
        let handler = self
            .on_dismiss
            .clone()
            .filter(|_| self.policy.allows(source))?;
        let back = self.return_focus.clone();
        Some(move |window: &mut Window, cx: &mut App| {
            if let Some(back) = &back {
                window.focus(back, cx);
            }
            handler(window, cx);
        })
    }
}

impl RenderOnce for Modal {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.claim_focus(window, cx);
        let escape = self.dismisser(DismissSource::Escape);
        let scrim = self.dismisser(DismissSource::Scrim);
        let title = self.title.resolve();
        let card = self.card(title, cx);

        let trap = FocusTrap::with_tab_stops(part(&self.id, "trap"), self.tab_stops).child(card);

        let spacing = cx.theme().metrics.spacing_4;
        let mut root = Occluder::new(self.id)
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p(px(spacing))
            .scrim_surface(cx)
            .opacity(self.opacity)
            .child(trap);
        if let Some(scrim) = scrim {
            root = root.on_mouse_down(MouseButton::Left, move |_, window, cx| scrim(window, cx));
        }
        if let Some(escape) = escape {
            root = root.on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    escape(window, cx);
                }
            });
        }
        root
    }
}

impl Modal {
    /// The dialog card: title, scrolling body and footer.
    fn card(&mut self, title: SharedString, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let header = div()
            .text_size(px(metrics.font_size_xl))
            .text_color(theme.text_primary)
            .child(title.clone());
        let body = div()
            .id(part(&self.id, "body"))
            .flex()
            .flex_col()
            .gap(px(metrics.spacing_2))
            .min_h_0()
            .overflow_y_scroll()
            .text_size(px(metrics.font_size_md))
            .text_color(theme.text_secondary)
            .children(std::mem::take(&mut self.body));
        let footer = div()
            .flex()
            .flex_row()
            .justify_end()
            .gap(px(metrics.spacing_2))
            .children(std::mem::take(&mut self.actions));
        div()
            .id(part(&self.id, "card"))
            .accessibility_id(format!("{}/card", self.id))
            .role(if self.alert {
                Role::AlertDialog
            } else {
                Role::Dialog
            })
            .aria_label(title)
            .flex()
            .flex_col()
            .gap(px(metrics.spacing_3))
            .p(px(metrics.spacing_4))
            .w_full()
            .max_w(px(self.size.width() * metrics.scale))
            .max_h_full()
            .rounded(px(metrics.radius_lg))
            .popover_surface(cx)
            // Clicks inside the card must not reach the scrim.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(header)
            .child(body)
            .child(footer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_gates_each_source() {
        let all = DismissPolicy::default();
        assert!(all.allows(DismissSource::Escape) && all.allows(DismissSource::Scrim));
        let strict = DismissPolicy {
            escape: false,
            scrim: false,
        };
        assert!(!strict.allows(DismissSource::Escape));
        assert!(!strict.allows(DismissSource::Scrim));
        let esc_only = DismissPolicy {
            scrim: false,
            ..all
        };
        assert!(esc_only.allows(DismissSource::Escape));
        assert!(!esc_only.allows(DismissSource::Scrim));
    }

    #[test]
    fn sizes_grow() {
        assert!(ModalSize::Small.width() < ModalSize::Medium.width());
        assert!(ModalSize::Medium.width() < ModalSize::Large.width());
    }
}
