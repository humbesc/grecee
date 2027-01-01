//! Theme-aware separator primitive.
//!
//! Responsibility: draw a thin themed line that splits content.

use gpui::prelude::*;
use gpui::{App, ElementId, Orientation, Pixels, Role, SharedString, Window, div, px};

use super::container::paint_frame;
use crate::Block;
use crate::blocks::prelude::*;
use crate::theme::ThemeContextExt as _;

/// A horizontal or vertical divider.
#[derive(IntoElement, Block)]
#[block(level = Frame)]
pub struct Separator {
    base: FrameData,
    id: ElementId,
    orientation: Orientation,
    length: Option<Pixels>,
    aria_label: Option<SharedString>,
}

impl Separator {
    /// Creates a horizontal separator.
    pub fn new() -> Self {
        Self {
            base: FrameData::default(),
            id: "greece-separator".into(),
            orientation: Orientation::Horizontal,
            length: None,
            aria_label: None,
        }
    }

    /// Creates a separator with an explicit stable id.
    pub fn with_id(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            ..Self::new()
        }
    }

    /// Sets a stable element id.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Sets the separator orientation.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Sets a fixed length. Horizontal separators default to full width;
    /// vertical separators default to full height.
    pub fn length(mut self, length: Pixels) -> Self {
        self.length = Some(length);
        self
    }

    /// Sets the accessible name.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }
}

impl Default for Separator {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Separator {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let thickness = px(metrics.border_width);
        let aria_label = self
            .aria_label
            .unwrap_or_else(|| crate::t!("greece-separator").into());
        let accessibility_id = self.id.to_string();
        let mut element = paint_frame(&self.base, div(), cx)
            .id(self.id)
            .accessibility_id(accessibility_id)
            .flex_none()
            .bg(theme.border)
            .role(Role::Splitter)
            .aria_label(aria_label);

        element = match self.orientation {
            Orientation::Horizontal => element
                .w(self.length.unwrap_or_else(|| px(metrics.spacing_6)))
                .h(thickness),
            Orientation::Vertical => element
                .w(thickness)
                .h(self.length.unwrap_or_else(|| px(metrics.spacing_6))),
        };
        element
    }
}

/// Convenience constructor for a horizontal [`Separator`].
pub fn separator() -> Separator {
    Separator::new()
}
