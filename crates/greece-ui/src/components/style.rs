//! Semantic interaction styling.
//!
//! [`StateStyle`] keeps the four interaction layers in a fixed order:
//! default, hover, pressed, then disabled. Keeping the order in one place makes
//! component state styling predictable and easy to test.

use gpui::{IsEmpty, Refineable, StyleRefinement};

/// Interaction state used when resolving a [`StateStyle`] outside GPUI.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ControlState {
    /// No pointer or focus state is active.
    #[default]
    Default,
    /// The pointer is over the control.
    Hover,
    /// The control is being pressed.
    Pressed,
    /// The control is disabled.
    Disabled,
}

/// A four-layer style for interactive primitives.
///
/// Layers are applied in this order:
///
/// 1. `default`
/// 2. `hover`
/// 3. `pressed`
/// 4. `disabled`
///
/// Later layers only overwrite fields they set, so a disabled style can change
/// just the background without clearing the rest of the control's appearance.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StateStyle {
    default: StyleRefinement,
    hover: StyleRefinement,
    pressed: StyleRefinement,
    disabled: StyleRefinement,
}

impl StateStyle {
    /// Creates an empty state style.
    pub fn new() -> Self {
        Self {
            default: StyleRefinement::default(),
            hover: StyleRefinement::default(),
            pressed: StyleRefinement::default(),
            disabled: StyleRefinement::default(),
        }
    }

    /// Sets the default (unmodified) layer.
    pub fn default(mut self, style: StyleRefinement) -> Self {
        self.default = style;
        self
    }

    /// Sets the default (unmodified) layer.
    pub fn base(self, style: StyleRefinement) -> Self {
        self.default(style)
    }

    /// Sets the hover layer.
    pub fn hover(mut self, style: StyleRefinement) -> Self {
        self.hover = style;
        self
    }

    /// Alias for [`StateStyle::hover`].
    pub fn hovered(self, style: StyleRefinement) -> Self {
        self.hover(style)
    }

    /// Sets the pressed layer.
    pub fn pressed(mut self, style: StyleRefinement) -> Self {
        self.pressed = style;
        self
    }

    /// Alias for [`StateStyle::pressed`].
    pub fn active(self, style: StyleRefinement) -> Self {
        self.pressed(style)
    }

    /// Sets the disabled layer.
    pub fn disabled(mut self, style: StyleRefinement) -> Self {
        self.disabled = style;
        self
    }

    /// Replaces all four layers at once.
    pub fn layers(
        mut self,
        default: StyleRefinement,
        hover: StyleRefinement,
        pressed: StyleRefinement,
        disabled: StyleRefinement,
    ) -> Self {
        self.default = default;
        self.hover = hover;
        self.pressed = pressed;
        self.disabled = disabled;
        self
    }

    /// Returns the layers in application order.
    pub fn ordered_layers(&self) -> [&StyleRefinement; 4] {
        [&self.default, &self.hover, &self.pressed, &self.disabled]
    }

    /// Resolves the style for a set of independent interaction flags.
    pub fn resolve(&self, hovered: bool, pressed: bool, disabled: bool) -> StyleRefinement {
        let mut resolved = self.default.clone();
        if hovered {
            resolved.refine(&self.hover);
        }
        if pressed {
            resolved.refine(&self.pressed);
        }
        if disabled {
            resolved.refine(&self.disabled);
        }
        resolved
    }

    /// Resolves the style for one semantic state.
    pub fn for_state(&self, state: ControlState) -> StyleRefinement {
        match state {
            ControlState::Default => self.resolve(false, false, false),
            ControlState::Hover => self.resolve(true, false, false),
            ControlState::Pressed => self.resolve(true, true, false),
            ControlState::Disabled => self.resolve(false, false, true),
        }
    }

    /// Returns whether every layer is empty.
    pub fn is_empty(&self) -> bool {
        self.default.is_empty()
            && self.hover.is_empty()
            && self.pressed.is_empty()
            && self.disabled.is_empty()
    }

    /// Layers `overrides` on top of this style, preserving the fixed order.
    pub fn overlay(&self, overrides: &StateStyle) -> StateStyle {
        let mut merged = self.clone();
        merged.default.refine(&overrides.default);
        merged.hover.refine(&overrides.hover);
        merged.pressed.refine(&overrides.pressed);
        merged.disabled.refine(&overrides.disabled);
        merged
    }
}

impl From<StyleRefinement> for StateStyle {
    fn from(style: StyleRefinement) -> Self {
        Self::new().default(style)
    }
}

/// Applies a semantic style to an element.
///
/// The default layer is applied first, followed by hover and pressed state
/// refinements. Disabled styling is applied last and suppresses hover and
/// pressed interaction styles.
pub fn apply_state_style<E>(mut element: E, state: &StateStyle, disabled: bool) -> E
where
    E: gpui::InteractiveElement + gpui::Styled + gpui::StatefulInteractiveElement,
{
    element.style().refine(&state.default);

    if disabled {
        element.style().refine(&state.disabled);
    } else {
        if !state.hover.is_empty() {
            let hover = state.hover.clone();
            element = element.hover(move |mut style| {
                style.refine(&hover);
                style
            });
        }
        if !state.pressed.is_empty() {
            let pressed = state.pressed.clone();
            element = element.active(move |mut style| {
                style.refine(&pressed);
                style
            });
        }
    }

    element
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{StyleRefinement, Styled, rgb};

    fn background(color: gpui::Hsla) -> StyleRefinement {
        StyleRefinement::default().bg(color)
    }

    #[test]
    fn state_style_layers_apply_in_fixed_order() {
        let default_color = rgb(0x000001).into();
        let hover_color = rgb(0x000002).into();
        let pressed_color = rgb(0x000003).into();
        let disabled_color = rgb(0x000004).into();
        let style = StateStyle::new()
            .default(background(default_color))
            .hover(background(hover_color))
            .pressed(background(pressed_color))
            .disabled(background(disabled_color));

        assert_eq!(
            style.for_state(ControlState::Default).background,
            Some(default_color.into())
        );
        assert_eq!(
            style.for_state(ControlState::Hover).background,
            Some(hover_color.into())
        );
        assert_eq!(
            style.for_state(ControlState::Pressed).background,
            Some(pressed_color.into())
        );
        assert_eq!(
            style.for_state(ControlState::Disabled).background,
            Some(disabled_color.into())
        );

        let all = style.resolve(true, true, true);
        assert_eq!(all.background, Some(disabled_color.into()));
    }

    #[test]
    fn state_style_layers_only_replace_fields_they_set() {
        let border = rgb(0x123456).into();
        let disabled_background = rgb(0x654321).into();
        let style = StateStyle::new()
            .default(StyleRefinement::default().border_color(border))
            .disabled(background(disabled_background));

        let resolved = style.resolve(false, false, true);
        assert_eq!(resolved.border_color, Some(border));
        assert_eq!(resolved.background, Some(disabled_background.into()));
        assert_eq!(style.ordered_layers()[3], &style.disabled);
        assert!(!style.is_empty());

        let empty = StateStyle::new();
        assert!(empty.is_empty());
    }
}
