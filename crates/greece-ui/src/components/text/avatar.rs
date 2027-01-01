//! A person or thing shown as an image, or as initials when there is no image.
//!
//! Responsibility: draw one avatar and pick its fallback initials.
//!
//! ```ignore
//! Avatar::new("ada", Msg::literal("Ada Lovelace")).image(source).size(AvatarSize::Lg);
//! Avatar::new("bob", Msg::literal("Bob")).square();
//! ```
//!
//! Layer: none. Not interactive, so it has no hover or focus state. Role:
//! `Image`, named by the name message.

use gpui::prelude::*;
use gpui::{App, ElementId, ImageSource, ObjectFit, Pixels, Role, Window, div, img, px};

use crate::msg::Msg;
use crate::theme::{Metrics, ThemeContextExt as _};

/// Avatar sizes, each read from the control heights in [`Metrics`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvatarSize {
    /// `control_height_sm`.
    Sm,
    /// `control_height_md`. The default.
    #[default]
    Md,
    /// `control_height_lg`.
    Lg,
}

impl AvatarSize {
    fn pixels(self, metrics: &Metrics) -> Pixels {
        px(match self {
            Self::Sm => metrics.control_height_sm,
            Self::Md => metrics.control_height_md,
            Self::Lg => metrics.control_height_lg,
        })
    }
}

pub use crate::blocks::initials;

/// An image or initials in a circle or rounded square.
#[derive(IntoElement)]
pub struct Avatar {
    id: ElementId,
    name: Msg,
    source: Option<ImageSource>,
    size: AvatarSize,
    square: bool,
}

impl Avatar {
    /// Creates an avatar for the person or thing called `name`.
    pub fn new(id: impl Into<ElementId>, name: impl Into<Msg>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            source: None,
            size: AvatarSize::Md,
            square: false,
        }
    }

    /// Shows this image. Without it the initials of the name are shown.
    pub fn image(mut self, source: impl Into<ImageSource>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// Picks a themed size.
    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// Uses a rounded square instead of a circle.
    pub fn square(mut self) -> Self {
        self.square = true;
        self
    }
}

impl RenderOnce for Avatar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let size = self.size.pixels(metrics);
        let name = self.name.resolve();
        let radius = if self.square {
            metrics.radius_md
        } else {
            metrics.radius_full
        };
        let accessibility_id = self.id.to_string();

        let base = div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .role(Role::Image)
            .aria_label(name.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .size(size)
            .rounded(px(radius));
        match self.source {
            Some(source) => base.child(img(source).size(size).object_fit(ObjectFit::Cover)),
            None => base
                .bg(theme.accent)
                .text_color(theme.accent_foreground)
                .text_size(px(metrics.font_size_md))
                .child(initials(&name)),
        }
    }
}
