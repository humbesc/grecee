//! Message text with theme typography.
//!
//! Responsibility: draw one [`Msg`] in a themed size, weight and color.
//!
//! ```ignore
//! Label::new("greece-save").emphasized();
//! Label::new(Msg::literal(user.name)).faint().sized(LabelSize::Sm);
//! Label::new("greece-close").spoken("greece-close-dialog");
//! ```
//!
//! Layer: none (text sits on whatever surface the caller draws). A label is
//! not interactive, so it has no hover, pressed or focus state; `disabled`
//! swaps in the disabled text color. Role: `Label`, named by the spoken
//! message when set, else by the visible one.

use gpui::prelude::*;
use gpui::{App, ElementId, FontWeight, Hsla, Pixels, Role, Window, div, px};

use crate::msg::Msg;
use crate::theme::{Metrics, ThemeContextExt as _};

/// Text sizes, each read from [`Metrics`] so they follow the UI scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LabelSize {
    /// `font_size_xs`.
    Xs,
    /// `font_size_sm`.
    Sm,
    /// `font_size_md`. The default.
    #[default]
    Md,
    /// `font_size_lg`.
    Lg,
    /// `font_size_xl`.
    Xl,
    /// `font_size_title`.
    Title,
}

impl LabelSize {
    /// The size in logical pixels for these metrics.
    pub fn pixels(self, metrics: &Metrics) -> Pixels {
        px(match self {
            Self::Xs => metrics.font_size_xs,
            Self::Sm => metrics.font_size_sm,
            Self::Md => metrics.font_size_md,
            Self::Lg => metrics.font_size_lg,
            Self::Xl => metrics.font_size_xl,
            Self::Title => metrics.font_size_title,
        })
    }
}

/// A text label that takes typography and color from the active theme.
#[derive(IntoElement)]
pub struct Label {
    id: ElementId,
    text: Msg,
    spoken: Option<Msg>,
    color: Option<Hsla>,
    size: Option<Pixels>,
    scale: LabelSize,
    weight: Option<FontWeight>,
    faint: bool,
    disabled: bool,
}

impl Label {
    /// Creates a label showing `text`.
    pub fn new(text: impl Into<Msg>) -> Self {
        let text = text.into();
        let id = match &text {
            Msg::Key { key, .. } => format!("greece-label:{key}"),
            Msg::Literal(text) => format!("greece-label:{text}"),
        };
        Self {
            id: id.into(),
            text,
            spoken: None,
            color: None,
            size: None,
            scale: LabelSize::Md,
            weight: None,
            faint: false,
            disabled: false,
        }
    }

    /// Creates a label with an explicit stable id.
    pub fn with_id(id: impl Into<ElementId>, text: impl Into<Msg>) -> Self {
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

    /// Picks a themed size.
    pub fn sized(mut self, size: LabelSize) -> Self {
        self.scale = size;
        self
    }

    /// Overrides the themed size with an exact one.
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
    pub fn bold(self) -> Self {
        self.weight(FontWeight::BOLD)
    }

    /// Renders the label with a semibold font.
    pub fn emphasized(self) -> Self {
        self.weight(FontWeight::SEMIBOLD)
    }

    /// Renders the label in the secondary text color.
    pub fn faint(mut self) -> Self {
        self.faint = true;
        self
    }

    /// Renders the label in the disabled text color.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets what assistive technology reads instead of the visible text.
    pub fn spoken(mut self, spoken: impl Into<Msg>) -> Self {
        self.spoken = Some(spoken.into());
        self
    }
}

impl RenderOnce for Label {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let color = self.color.unwrap_or(if self.disabled {
            theme.text_disabled
        } else if self.faint {
            theme.text_secondary
        } else {
            theme.text_primary
        });
        let size = self
            .size
            .unwrap_or_else(|| self.scale.pixels(&theme.metrics));
        let weight = self.weight.unwrap_or(FontWeight::NORMAL);
        let text = self.text.resolve();
        let spoken = self.spoken.map_or_else(|| text.clone(), |m| m.resolve());
        let accessibility_id = self.id.to_string();

        div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .role(Role::Label)
            .aria_label(spoken)
            .text_color(color)
            .text_size(size)
            .font_weight(weight)
            .child(text)
    }
}

/// Convenience constructor for a [`Label`].
pub fn label(text: impl Into<Msg>) -> Label {
    Label::new(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    #[test]
    fn sizes_climb_with_the_scale() {
        let m = Theme::light().metrics;
        let all = [
            LabelSize::Xs,
            LabelSize::Sm,
            LabelSize::Md,
            LabelSize::Lg,
            LabelSize::Xl,
            LabelSize::Title,
        ];
        assert!(all.windows(2).all(|w| w[0].pixels(&m) < w[1].pixels(&m)));
    }
}
