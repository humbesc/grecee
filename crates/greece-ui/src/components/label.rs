//! Theme-aware text label primitive.

use gpui::prelude::*;
use gpui::{App, ElementId, FontWeight, Hsla, Pixels, Role, SharedString, Window, div, px};

use crate::theme::ThemeContextExt as _;

/// A text label that takes typography and color from the active theme.
#[derive(IntoElement)]
pub struct Label {
    id: ElementId,
    text: SharedString,
    color: Option<Hsla>,
    size: Option<Pixels>,
    weight: Option<FontWeight>,
}

impl Label {
    /// Creates a label with the given text.
    pub fn new(text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            id: format!("greece-label:{text}").into(),
            text,
            color: None,
            size: None,
            weight: None,
        }
    }

    /// Creates a label with an explicit stable id.
    pub fn with_id(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            ..Self::new(text)
        }
    }

    /// Sets a stable element id.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Overrides the theme text color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Overrides the theme font size.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    /// Alias for [`Label::size`].
    pub fn text_size(self, size: Pixels) -> Self {
        self.size(size)
    }

    /// Sets the font weight.
    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = Some(weight);
        self
    }

    /// Renders the label with a bold font.
    pub fn bold(mut self) -> Self {
        self.weight = Some(FontWeight::BOLD);
        self
    }
}

impl RenderOnce for Label {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let color = self.color.unwrap_or(theme.text_primary);
        let size = self.size.unwrap_or_else(|| px(metrics.font_size_md));
        let weight = self.weight.unwrap_or(FontWeight::NORMAL);
        let text = self.text;
        let accessibility_id = self.id.to_string();

        div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .role(Role::Label)
            .aria_label(text.clone())
            .text_color(color)
            .text_size(size)
            .font_weight(weight)
            .child(text)
    }
}

/// Convenience constructor for a [`Label`].
pub fn label(text: impl Into<SharedString>) -> Label {
    Label::new(text)
}
