//! Variants, sizes, shapes and the style stack of a [`Button`](super::Button).
//!
//! Responsibility: turn a variant, the caller's look overrides and the state
//! flags into one four-layer [`StateStyle`] from theme tokens. It draws
//! nothing and knows no element.

use gpui::{Hsla, StyleRefinement, Styled as _, transparent_black};

use crate::components::style::StateStyle;
use crate::theme::Theme;

/// Lightness added to a tint or fill to get its hover color. A derived step,
/// not a size, so it is a constant and not a token.
const HOVER_LIGHTNESS_STEP: f32 = 0.06;

/// Visual variants for [`Button`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ButtonVariant {
    /// Filled accent button for the primary action.
    Primary,
    /// Neutral control-layer button. The default.
    #[default]
    Secondary,
    /// Low-emphasis button with no filled background.
    Ghost,
    /// Faint ground fill that brightens on hover.
    Quiet,
    /// Destructive action button.
    Destructive,
    /// Bordered transparent button.
    Outline,
}

/// Height, type size and padding of a [`Button`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ButtonSize {
    /// Compact control.
    Small,
    /// Regular control.
    #[default]
    Default,
    /// Large, touch-friendly control.
    Large,
}

/// Where a [`Button`] sits.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ButtonShape {
    /// A free-standing control.
    #[default]
    Standard,
    /// A line of a list: full width, content at the start, no border.
    Row,
    /// An icon of a bar: compact, borderless, square when icon-only.
    Barred,
}

impl ButtonSize {
    pub(super) fn height(self, theme: &Theme) -> f32 {
        let m = &theme.metrics;
        match self {
            Self::Small => m.control_height_sm,
            Self::Default => m.control_height_md,
            Self::Large => m.control_height_lg,
        }
    }

    pub(super) fn font(self, theme: &Theme) -> f32 {
        let m = &theme.metrics;
        match self {
            Self::Small => m.font_size_sm,
            Self::Default => m.font_size_md,
            Self::Large => m.font_size_lg,
        }
    }

    pub(super) fn pad_x(self, theme: &Theme) -> f32 {
        let m = &theme.metrics;
        match self {
            Self::Small => m.spacing_2,
            Self::Default => m.spacing_3,
            Self::Large => m.spacing_4,
        }
    }

    pub(super) fn icon(self, theme: &Theme) -> f32 {
        let m = &theme.metrics;
        match self {
            Self::Small => m.icon_size_sm,
            Self::Default => m.icon_size_md,
            Self::Large => m.icon_size_lg,
        }
    }
}

pub(super) fn lighten(color: Hsla) -> Hsla {
    Hsla {
        l: (color.l + HOVER_LIGHTNESS_STEP).min(1.0),
        ..color
    }
}

/// A fully transparent color, for borders and fills that must not show.
pub(super) fn clear() -> Hsla {
    transparent_black()
}

pub(super) fn layer() -> StyleRefinement {
    StyleRefinement::default()
}

impl ButtonVariant {
    /// Whether the variant paints a solid fill behind its text.
    pub(super) fn filled(self) -> bool {
        matches!(self, Self::Primary | Self::Destructive)
    }

    /// The text and icon color at rest.
    pub(super) fn foreground(self, theme: &Theme) -> Hsla {
        match self {
            Self::Primary => theme.accent_foreground,
            Self::Destructive => theme.destructive_foreground,
            _ => theme.text_primary,
        }
    }

    /// The color of the thin line between the two halves of a split button.
    pub(super) fn divider(self, theme: &Theme) -> Hsla {
        if self.filled() {
            self.foreground(theme).alpha(theme.layers.glass_fill)
        } else {
            theme.border
        }
    }

    /// The four interaction layers of the variant, from tokens only.
    pub(super) fn state_style(self, theme: &Theme) -> StateStyle {
        let disabled_text = layer().text_color(theme.text_disabled);
        let disabled_fill = disabled_text.clone().bg(theme.surface_hover);
        let quiet_border = layer().border_color(clear());
        let (default, hover, pressed, disabled) = match self {
            Self::Primary => (
                layer()
                    .bg(theme.accent)
                    .text_color(theme.accent_foreground)
                    .border_color(theme.accent),
                layer()
                    .bg(theme.accent_hover)
                    .border_color(theme.accent_hover),
                layer()
                    .bg(theme.accent_hover)
                    .border_color(theme.accent_hover),
                disabled_fill.border_color(theme.border),
            ),
            Self::Secondary => (
                layer()
                    .bg(theme.control)
                    .text_color(theme.text_primary)
                    .border_color(theme.border),
                layer().bg(theme.control_hover),
                layer().bg(theme.control_active),
                disabled_fill.border_color(theme.border),
            ),
            Self::Ghost => (
                quiet_border.text_color(theme.text_primary),
                layer().bg(theme.surface_hover),
                layer().bg(theme.surface_active),
                disabled_text.border_color(clear()),
            ),
            Self::Quiet => (
                layer()
                    .bg(theme.control_quiet)
                    .text_color(theme.text_primary)
                    .border_color(clear()),
                layer().bg(theme.control_hover),
                layer().bg(theme.control_active),
                disabled_text.border_color(clear()),
            ),
            Self::Destructive => (
                layer()
                    .bg(theme.destructive)
                    .text_color(theme.destructive_foreground)
                    .border_color(theme.destructive),
                layer()
                    .bg(theme.danger_hover)
                    .border_color(theme.danger_hover),
                layer()
                    .bg(theme.danger_hover)
                    .border_color(theme.danger_hover),
                disabled_fill.border_color(theme.border),
            ),
            Self::Outline => (
                layer()
                    .text_color(theme.text_primary)
                    .border_color(theme.border),
                layer().bg(theme.surface_hover),
                layer().bg(theme.surface_active),
                disabled_text.border_color(theme.border),
            ),
        };
        StateStyle::new().layers(default, hover, pressed, disabled)
    }
}

/// Look overrides: colors and surfaces the caller sets on one button.
#[derive(Clone, Debug, Default)]
pub(super) struct Look {
    /// Text and icon color.
    pub(super) text: Option<Hsla>,
    /// Accent of the button: the fill of a filled variant, else the text.
    pub(super) tint: Option<Hsla>,
    /// Explicit fill and hover fill.
    pub(super) fill: Option<(Hsla, Hsla)>,
    pub(super) frosted: bool,
    pub(super) backgroundless: bool,
    pub(super) hoverless: bool,
}

/// State flags that change how the button looks or is announced.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Flags {
    pub(super) selected: bool,
    pub(super) toggled: Option<bool>,
    pub(super) expanded: Option<bool>,
    pub(super) status: Option<Hsla>,
}
/// Builds the full layer stack: variant, then look, then flags.
pub(super) fn resolve_style(
    variant: ButtonVariant,
    look: &Look,
    flags: &Flags,
    theme: &Theme,
) -> StateStyle {
    let mut style = variant.state_style(theme);
    let mut over = StateStyle::new();
    if let Some(tint) = look.tint {
        over = if variant.filled() {
            over.layers(
                layer().bg(tint).border_color(tint),
                layer().bg(lighten(tint)).border_color(lighten(tint)),
                layer().bg(lighten(tint)).border_color(lighten(tint)),
                layer(),
            )
        } else {
            over.default(layer().text_color(tint))
        };
    }
    if let Some((fill, hover)) = look.fill {
        over = over.layers(
            layer().bg(fill),
            layer().bg(hover),
            layer().bg(hover),
            layer(),
        );
    }
    style = style.overlay(&over);
    let mut last = StateStyle::new();
    let on = if variant.filled() {
        theme.accent_hover
    } else {
        theme.control_active
    };
    if flags.selected {
        last = last.default(layer().bg(theme.sidebar_accent));
    }
    if flags.toggled == Some(true) {
        last = last.default(layer().bg(on));
    }
    style = style.overlay(&last);
    if look.frosted {
        // The glass layer paints the fill; only hover and pressed tint it.
        style = style.overlay(&StateStyle::new().layers(
            layer(),
            layer().bg(theme.control_hover),
            layer().bg(theme.control_active),
            layer(),
        ));
    }
    if look.hoverless {
        style = style.hover(layer()).pressed(layer());
    }
    if let Some(text) = look.text {
        style = style.overlay(&StateStyle::new().default(layer().text_color(text)));
    }
    style
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::ControlState;

    fn bg(style: &StateStyle, state: ControlState) -> Option<gpui::Fill> {
        style.for_state(state).background
    }

    #[test]
    fn default_variant_is_secondary() {
        assert_eq!(ButtonVariant::default(), ButtonVariant::Secondary);
    }

    #[test]
    fn fill_overrides_the_variant_fill() {
        let theme = Theme::light();
        let (a, b) = (gpui::rgb(0x111111).into(), gpui::rgb(0x222222).into());
        let look = Look {
            fill: Some((a, b)),
            ..Look::default()
        };
        let style = resolve_style(ButtonVariant::Secondary, &look, &Flags::default(), &theme);
        assert_eq!(bg(&style, ControlState::Default), Some(a.into()));
        assert_eq!(bg(&style, ControlState::Hover), Some(b.into()));
    }

    #[test]
    fn tint_fills_a_filled_variant_and_colors_a_plain_one() {
        let theme = Theme::light();
        let tint: Hsla = gpui::rgb(0x336699).into();
        let look = Look {
            tint: Some(tint),
            ..Look::default()
        };
        let filled = resolve_style(ButtonVariant::Primary, &look, &Flags::default(), &theme);
        assert_eq!(bg(&filled, ControlState::Default), Some(tint.into()));
        let plain = resolve_style(ButtonVariant::Ghost, &look, &Flags::default(), &theme);
        assert_eq!(bg(&plain, ControlState::Default), None);
        assert_eq!(
            plain.for_state(ControlState::Default).text.color,
            Some(tint)
        );
    }

    #[test]
    fn hoverless_drops_hover_and_pressed() {
        let theme = Theme::light();
        let look = Look {
            hoverless: true,
            ..Look::default()
        };
        let style = resolve_style(ButtonVariant::Ghost, &look, &Flags::default(), &theme);
        assert_eq!(
            bg(&style, ControlState::Hover),
            bg(&style, ControlState::Default)
        );
        assert_eq!(
            bg(&style, ControlState::Pressed),
            bg(&style, ControlState::Default)
        );
    }

    #[test]
    fn toggled_on_changes_the_resting_fill() {
        let theme = Theme::light();
        let flags = Flags {
            toggled: Some(true),
            ..Flags::default()
        };
        let on = resolve_style(ButtonVariant::Ghost, &Look::default(), &flags, &theme);
        assert_eq!(
            bg(&on, ControlState::Default),
            Some(theme.control_active.into())
        );
    }

    #[test]
    fn disabled_text_uses_the_disabled_token() {
        let theme = Theme::light();
        for variant in [
            ButtonVariant::Primary,
            ButtonVariant::Secondary,
            ButtonVariant::Ghost,
            ButtonVariant::Quiet,
            ButtonVariant::Destructive,
            ButtonVariant::Outline,
        ] {
            let style = resolve_style(variant, &Look::default(), &Flags::default(), &theme);
            assert_eq!(
                style.for_state(ControlState::Disabled).text.color,
                Some(theme.text_disabled),
                "{variant:?}"
            );
        }
    }
}
