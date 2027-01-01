//! Visual block `StatusMark` and `Note`.
//!
//! Responsibility: the small mark that shows a feedback kind (its icon tinted
//! with the `status_*` color, or a round dot), and the title + message column
//! that Notice, Toast and Modal headers share.

use gpui::prelude::*;
use gpui::{App, Div, FontWeight, IntoElement, Window, div, img, px, svg};

use crate::components::{FeedbackKind, IconSource};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// A small round mark in the kind's color, or the caller's icon tinted with it.
///
/// Decorative: it has no role, the text next to it carries the meaning.
#[derive(IntoElement)]
pub struct StatusMark {
    kind: FeedbackKind,
    icon: Option<IconSource>,
}

impl StatusMark {
    /// The mark for `kind`.
    pub fn new(kind: FeedbackKind) -> Self {
        Self { kind, icon: None }
    }

    /// Uses `icon` instead of the round dot.
    pub fn icon(mut self, icon: IconSource) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl RenderOnce for StatusMark {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let size = px(metrics.icon_size_sm);
        let color = self.kind.color(theme);
        let frame = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(size);
        match self.icon {
            Some(IconSource::SvgPath(path)) => {
                frame.child(svg().path(path).size(size).text_color(color))
            }
            Some(IconSource::Image(source)) => frame.child(img(source).size(size)),
            None => frame.child(
                div()
                    .size(px(metrics.spacing_2))
                    .rounded(px(metrics.radius_full))
                    .bg(color),
            ),
        }
    }
}

/// A semibold title above a message, in one shrinkable column.
#[derive(IntoElement)]
pub struct Note {
    title: Option<Msg>,
    message: Msg,
    centered: bool,
}

impl Note {
    /// A note with `message` and no title.
    pub fn new(message: Msg) -> Self {
        Self { title: None, message, centered: false }
    }

    /// Sets the title line.
    pub fn title(mut self, title: Msg) -> Self {
        self.title = Some(title);
        self
    }

    /// Centers the text.
    pub fn centered(mut self, centered: bool) -> Self {
        self.centered = centered;
        self
    }
}

impl RenderOnce for Note {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let column: Div = div().flex().flex_col().min_w_0();
        column
            .when(self.centered, |this| this.items_center().text_center())
            .children(
                self.title
                    .map(|t| div().font_weight(FontWeight::SEMIBOLD).child(t.resolve())),
            )
            .child(self.message.resolve())
    }
}
