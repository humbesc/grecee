//! The themed toast card (the stack lives in greece-core).
//!
//! Responsibility: draw one toast: status mark, optional title, message,
//! optional action and a dismiss button. Timing and stacking belong to
//! `ToastStack`.
//!
//! Layer: `popover`. Role: a live region, `Alert` for errors and warnings and
//! `Status` for the rest, named "<Kind>: <message>".
//!
//! Keyboard: Tab reaches the action and the dismiss button; Enter or Space
//! presses the focused one.
//!
//! ```ignore
//! ToastCard::new("saved", Msg::literal("Saved"))
//!     .kind(FeedbackKind::Success)
//!     .on_dismiss(|_, _, _| {})
//! ```

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{App, ClickEvent, ElementId, Window, div, px, transparent_black};

use super::kind::{FeedbackKind, status_mark};
use crate::components::{Button, ButtonVariant, IconSource};
use crate::interactive::{Interaction, interactive};
use crate::msg::Msg;
use crate::surface::Glass as _;
use crate::theme::ThemeContextExt as _;

/// Widest a toast grows, in multiples of the medium control height.
const MAX_WIDTH_CONTROLS: f32 = 10.0;
/// The glyph on the dismiss button. Decorative: the button is named by a message.
const DISMISS_GLYPH: &str = "\u{2715}";

type Handler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// One toast notification.
#[derive(IntoElement)]
pub struct ToastCard {
    id: ElementId,
    message: Msg,
    title: Option<Msg>,
    kind: FeedbackKind,
    icon: Option<IconSource>,
    action: Option<(Msg, Handler)>,
    on_dismiss: Option<Handler>,
}

impl ToastCard {
    /// Creates a toast with a stable id and a message.
    pub fn new(id: impl Into<ElementId>, message: impl Into<Msg>) -> Self {
        Self {
            id: id.into(),
            message: message.into(),
            title: None,
            kind: FeedbackKind::default(),
            icon: None,
            action: None,
            on_dismiss: None,
        }
    }

    /// Sets a bold first line.
    pub fn title(mut self, title: impl Into<Msg>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the kind, which picks the mark color and the live-region role.
    pub fn kind(mut self, kind: FeedbackKind) -> Self {
        self.kind = kind;
        self
    }

    /// Replaces the round mark with an icon tinted by the kind.
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Adds an action button.
    pub fn action(
        mut self,
        label: impl Into<Msg>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(handler)));
        self
    }

    /// Shows a dismiss button and reports its press.
    pub fn on_dismiss(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ToastCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let name = self.kind.announce(&self.message);
        let child_id =
            |name: &'static str| ElementId::NamedChild(Arc::new(self.id.clone()), name.into());

        let dismiss = self.on_dismiss.map(|handler| {
            interactive(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(metrics.control_height_sm))
                    .rounded(px(metrics.radius_sm))
                    .border(px(metrics.border_width))
                    .border_color(transparent_black())
                    .text_color(theme.text_secondary)
                    .text_size(px(metrics.font_size_sm))
                    .cursor_pointer(),
                Interaction {
                    id: child_id("dismiss"),
                    role: gpui::Role::Button,
                    label: Msg::key("greece-toast-dismiss").resolve(),
                    disabled: false,
                    focus: None,
                    focusable: true,
                },
            )
            .hover(|style| style.bg(theme.surface_hover))
            .focus_visible(|style| style.border_color(theme.border_focused))
            .on_click(move |event, window, cx| handler(event, window, cx))
            .child(DISMISS_GLYPH)
        });
        let action = self.action.map(|(label, handler)| {
            Button::new(child_id("action"), label.resolve())
                .variant(ButtonVariant::Ghost)
                .on_click(move |event, window, cx| handler(event, window, cx))
        });

        div()
            .id(self.id.clone())
            .accessibility_id(self.id.to_string())
            .role(self.kind.role())
            .aria_label(name)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_3))
            .max_w(px(metrics.control_height_md * MAX_WIDTH_CONTROLS))
            .px(px(metrics.spacing_3))
            .py(px(metrics.spacing_2))
            .rounded(px(metrics.radius_md))
            .popover_surface(cx)
            .text_size(px(metrics.font_size_md))
            .child(status_mark(self.kind, self.icon.as_ref(), theme))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .children(self.title.map(|title| {
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(title.resolve())
                    }))
                    .child(self.message.resolve()),
            )
            .children(action)
            .children(dismiss)
    }
}
