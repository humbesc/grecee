//! Semantic interaction styling.
//!
//! [`StateStyle`] keeps the four interaction layers in a fixed order:
//! default, hover, pressed, then disabled. Keeping the order in one place makes
//! component state styling predictable and easy to test.

use gpui::{Fill, Hsla, IsEmpty, Refineable, Rgba, StyleRefinement};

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
    pub(crate) hover: StyleRefinement,
    pub(crate) pressed: StyleRefinement,
    disabled: StyleRefinement,
}

impl StateStyle {
    /// Layers `default` and `hover` refinements over the existing ones, so a
    /// block can add fills without a second gpui `.hover()` on the element.
    pub(crate) fn layer(&mut self, default: Option<&StyleRefinement>, hover: &StyleRefinement) {
        if let Some(default) = default {
            self.default.refine(default);
        }
        self.hover.refine(hover);
    }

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

    /// Blends two resolved layers: `t == 0` is `from`, `t == 1` is `to`. Colors
    /// (`bg`, `border_color`, text color) and opacity are lerped; a color that
    /// only `to` sets fades in from transparent (text switches at 0.5). Every
    /// other field switches at `t >= 0.5`.
    pub fn blend(from: &StyleRefinement, to: &StyleRefinement, t: f32) -> StyleRefinement {
        let t = t.clamp(0.0, 1.0);
        let mut out = if t >= 0.5 { to.clone() } else { from.clone() };
        let solid = |fill: &Option<Fill>| fill.as_ref().and_then(Fill::color).and_then(|b| b.as_solid());
        if let Some(to_bg) = solid(&to.background) {
            let from_bg = solid(&from.background).unwrap_or_else(|| transparent(to_bg));
            out.background = Some(lerp_color(from_bg, to_bg, t).into());
        }
        if let Some(to_border) = to.border_color {
            let from_border = from.border_color.unwrap_or_else(|| transparent(to_border));
            out.border_color = Some(lerp_color(from_border, to_border, t));
        }
        if let (Some(a), Some(b)) = (from.text.color, to.text.color) {
            out.text.color = Some(lerp_color(a, b, t));
        }
        if let (Some(a), Some(b)) = (from.opacity, to.opacity) {
            out.opacity = Some(a + (b - a) * t);
        }
        out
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

fn transparent(color: Hsla) -> Hsla {
    Hsla { a: 0.0, ..color }
}

fn lerp_color(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b) = (Rgba::from(a), Rgba::from(b));
    let mix = |x: f32, y: f32| x + (y - x) * t;
    Rgba { r: mix(a.r, b.r), g: mix(a.g, b.g), b: mix(a.b, b.b), a: mix(a.a, b.a) }.into()
}

/// Like [`apply_state_style`], but an animated layer is not gpui's instant
/// `.hover()` / `.active()`: the default layer blends into the hover layer by
/// `hover` (`0..=1`, from the animator) and then into the pressed layer by
/// `press`, so the style is applied once. `None` keeps the native one for that layer.
pub fn apply_animated_state_style<E>(
    mut element: E,
    state: &StateStyle,
    disabled: bool,
    hover: Option<f32>,
    press: Option<f32>,
) -> E
where
    E: gpui::InteractiveElement + gpui::Styled + gpui::StatefulInteractiveElement,
{
    if disabled || (hover.is_none() && press.is_none()) {
        return apply_state_style(element, state, disabled);
    }
    // Resting layers (0 or 1) are refined as they are; only a moving one is
    // blended, so a page of resting controls costs what the native path costs.
    let resting = |t: Option<f32>| t.is_none_or(|t| t <= 0.0 || t >= 1.0);
    let on = |t: Option<f32>| t.is_some_and(|t| t >= 1.0);
    if resting(hover) && resting(press) {
        let style = element.style();
        style.refine(&state.default);
        if on(hover) {
            style.refine(&state.hover);
        }
        if on(press) {
            style.refine(&state.pressed);
        }
    } else {
        let mut layer = match hover {
            Some(t) => StateStyle::blend(&state.default, &state.resolve(true, false, false), t),
            None => state.default.clone(),
        };
        if let Some(t) = press {
            layer = StateStyle::blend(&layer, &state.resolve(true, true, false), t);
        }
        element.style().refine(&layer);
    }
    if hover.is_none() && !state.hover.is_empty() {
        let hovered = state.hover.clone();
        element = element.hover(move |mut style| {
            style.refine(&hovered);
            style
        });
    }
    if press.is_none() && !state.pressed.is_empty() {
        let pressed = state.pressed.clone();
        element = element.active(move |mut style| {
            style.refine(&pressed);
            style
        });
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

    #[test]
    fn blend_ends_are_the_layers_and_middle_is_between() {
        let a = rgb(0x000000).into();
        let b = rgb(0xffffff).into();
        let (from, to) = (background(a), background(b));
        let at = |t| StateStyle::blend(&from, &to, t).background.and_then(|f| f.color()).and_then(|c| c.as_solid());
        assert_eq!(at(0.0).map(|c| c.l), Some(0.0));
        assert!((at(1.0).unwrap().l - 1.0).abs() < 1e-4);
        let mid = at(0.5).unwrap().l;
        assert!(mid > 0.3 && mid < 0.8, "{mid}");
    }

    #[test]
    fn blend_fades_in_a_color_only_the_target_sets() {
        let to = background(rgb(0x336699).into());
        let out = StateStyle::blend(&StyleRefinement::default(), &to, 0.0);
        let alpha = out.background.and_then(|f| f.color()).and_then(|c| c.as_solid()).map(|c| c.a);
        assert_eq!(alpha, Some(0.0));
    }
}
