//! Icon primitive backed by GPUI SVG or image sources.

use gpui::prelude::*;
use gpui::{
    App, ElementId, Hsla, ImageSource, Pixels, Role, SharedString, Window, div, img, px, svg,
};

use crate::theme::ThemeContextExt as _;

/// A source accepted by [`Icon`].
#[derive(Clone)]
pub enum IconSource {
    /// An embedded or file-backed SVG icon path.
    SvgPath(SharedString),
    /// A GPUI image source, such as a decoded image or custom image loader.
    Image(ImageSource),
}

impl From<&'static str> for IconSource {
    fn from(path: &'static str) -> Self {
        Self::SvgPath(path.into())
    }
}

impl From<String> for IconSource {
    fn from(path: String) -> Self {
        Self::SvgPath(path.into())
    }
}

impl From<SharedString> for IconSource {
    fn from(path: SharedString) -> Self {
        Self::SvgPath(path)
    }
}

impl From<ImageSource> for IconSource {
    fn from(source: ImageSource) -> Self {
        Self::Image(source)
    }
}

impl From<&std::path::Path> for IconSource {
    fn from(path: &std::path::Path) -> Self {
        Self::SvgPath(path.to_string_lossy().into_owned().into())
    }
}

impl From<std::path::PathBuf> for IconSource {
    fn from(path: std::path::PathBuf) -> Self {
        Self::SvgPath(path.to_string_lossy().into_owned().into())
    }
}

/// An accessible SVG or image icon.
#[derive(IntoElement)]
pub struct Icon {
    id: ElementId,
    source: IconSource,
    size: Option<Pixels>,
    color: Option<Hsla>,
    aria_label: Option<SharedString>,
}

impl Icon {
    /// Creates an icon from an SVG path or GPUI image source.
    pub fn new(source: impl Into<IconSource>) -> Self {
        let source = source.into();
        let id = match &source {
            IconSource::SvgPath(path) => format!("greece-icon:{path}").into(),
            IconSource::Image(_) => "greece-icon:image".into(),
        };
        Self {
            id,
            source,
            size: None,
            color: None,
            aria_label: None,
        }
    }

    /// Creates an icon with an explicit stable id.
    pub fn with_id(id: impl Into<ElementId>, source: impl Into<IconSource>) -> Self {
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

    /// Sets the logical-pixel size.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the icon color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the accessible name.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Alias for [`Icon::aria_label`].
    pub fn alt(self, label: impl Into<SharedString>) -> Self {
        self.aria_label(label)
    }
}

impl RenderOnce for Icon {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let size = self.size.unwrap_or_else(|| px(theme.metrics.font_size_lg));
        let color = self.color.unwrap_or(theme.text_primary);
        let aria_label = self
            .aria_label
            .unwrap_or_else(|| crate::t!("greece-icon").into());
        let accessibility_id = self.id.to_string();
        let icon = match self.source {
            IconSource::SvgPath(path) => svg()
                .path(path)
                .size(size)
                .text_color(color)
                .into_any_element(),
            IconSource::Image(source) => img(source).size(size).into_any_element(),
        };

        div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(size)
            .role(Role::Image)
            .aria_label(aria_label)
            .child(icon)
    }
}

/// Convenience constructor for an [`Icon`].
pub fn icon(source: impl Into<IconSource>) -> Icon {
    Icon::new(source)
}
