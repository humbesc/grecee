//! Theme-aware image primitive.
//!
//! Responsibility: draw one image at a themed size, named for assistive
//! technology by a [`Msg`]. Not interactive, so it has no states. Role: `Image`.
//!
//! ```ignore
//! Image::new(source).size(px(64.0)).alt(Msg::literal(photo.title));
//! ```

use gpui::prelude::*;
use gpui::{
    App, ElementId, ImageSource, ObjectFit, Pixels, Role, Window, div, img, px,
};

use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// An accessible GPUI image.
#[derive(IntoElement)]
pub struct Image {
    id: ElementId,
    source: ImageSource,
    width: Option<Pixels>,
    height: Option<Pixels>,
    object_fit: ObjectFit,
    aria_label: Option<Msg>,
}

impl Image {
    /// Creates an image from any GPUI [`ImageSource`].
    pub fn new(source: impl Into<ImageSource>) -> Self {
        Self {
            id: "greece-image".into(),
            source: source.into(),
            width: None,
            height: None,
            object_fit: ObjectFit::Contain,
            aria_label: None,
        }
    }

    /// Creates an image with an explicit stable id.
    pub fn with_id(id: impl Into<ElementId>, source: impl Into<ImageSource>) -> Self {
        Self {
            id: id.into(),
            ..Self::new(source)
        }
    }

    /// Sets a stable element id.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Sets the rendered width.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets the rendered height.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /// Sets both width and height.
    pub fn size(mut self, size: Pixels) -> Self {
        self.width = Some(size);
        self.height = Some(size);
        self
    }

    /// Sets how the source fits its bounds.
    pub fn object_fit(mut self, object_fit: ObjectFit) -> Self {
        self.object_fit = object_fit;
        self
    }

    /// Sets the accessible name.
    pub fn aria_label(mut self, label: impl Into<Msg>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Alias for [`Image::aria_label`].
    pub fn alt(self, label: impl Into<Msg>) -> Self {
        self.aria_label(label)
    }
}

impl RenderOnce for Image {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let metrics = &cx.theme().metrics;
        let width = self.width.unwrap_or_else(|| px(metrics.row_height_lg));
        let height = self.height.unwrap_or_else(|| px(metrics.row_height_lg));
        let aria_label = self
            .aria_label
            .unwrap_or_else(|| Msg::key("greece-image"))
            .resolve();
        let accessibility_id = self.id.to_string();

        let image = img(self.source)
            .w(width)
            .h(height)
            .object_fit(self.object_fit);

        div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .w(width)
            .h(height)
            .role(Role::Image)
            .aria_label(aria_label)
            .child(image)
    }
}

/// Convenience constructor for an [`Image`].
pub fn image(source: impl Into<ImageSource>) -> Image {
    Image::new(source)
}
