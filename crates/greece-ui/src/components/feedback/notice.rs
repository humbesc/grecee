//! An inline banner.
//!
//! Responsibility: show a status message inside a page: mark, optional title
//! and message. Layer: `surface`, with the kind's color on the hairline.
//! Role: a live region, `Alert` for errors and warnings and `Status` for the
//! rest. A notice is not interactive, so it has no keys of its own.
//!
//! ```ignore
//! Notice::new("saved", Msg::key("saved-message")).kind(FeedbackKind::Success)
//! Notice::new("oops", Msg::key("save-failed")).failed().centered()
//! ```

use gpui::prelude::*;
use gpui::{App, ElementId, Window, div, px};

use super::kind::{FeedbackKind, status_mark};
use crate::components::IconSource;
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// An inline status banner.
#[derive(IntoElement)]
pub struct Notice {
    id: ElementId,
    message: Msg,
    title: Option<Msg>,
    kind: FeedbackKind,
    icon: Option<IconSource>,
    centered: bool,
}

impl Notice {
    /// Creates a notice with a stable id and a message.
    pub fn new(id: impl Into<ElementId>, message: impl Into<Msg>) -> Self {
        Self {
            id: id.into(),
            message: message.into(),
            title: None,
            kind: FeedbackKind::default(),
            icon: None,
            centered: false,
        }
    }

    /// Sets a bold first line.
    pub fn title(mut self, title: impl Into<Msg>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the kind, which picks the color and the live-region role.
    pub fn kind(mut self, kind: FeedbackKind) -> Self {
        self.kind = kind;
        self
    }

    /// Shorthand for the error kind.
    pub fn failed(self) -> Self {
        self.kind(FeedbackKind::Error)
    }

    /// Replaces the round mark with an icon tinted by the kind.
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Centers the content.
    pub fn centered(mut self) -> Self {
        self.centered = true;
        self
    }
}

impl RenderOnce for Notice {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let name = self.kind.announce(&self.message);
        div()
            .id(self.id.clone())
            .accessibility_id(self.id.to_string())
            .role(self.kind.role())
            .aria_label(name)
            .flex()
            .flex_row()
            .items_center()
            .when(self.centered, |this| this.justify_center())
            .gap(px(metrics.spacing_3))
            .w_full()
            .px(px(metrics.spacing_3))
            .py(px(metrics.spacing_2))
            .rounded(px(metrics.radius_md))
            .border(px(metrics.border_width))
            .border_color(self.kind.color(theme))
            .bg(theme.surface)
            .text_color(theme.text_primary)
            .text_size(px(metrics.font_size_md))
            .child(status_mark(self.kind, self.icon.as_ref(), theme))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .when(self.centered, |this| this.items_center().text_center())
                    .children(self.title.map(|title| {
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(title.resolve())
                    }))
                    .child(self.message.resolve()),
            )
    }
}
