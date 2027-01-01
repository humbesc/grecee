//! Paints the translucent layers of plan section 7.3, or their solid fallback.
//!
//! Responsibility: the one place that turns a layer (glass, popover, bar,
//! scrim) into fills, hairline, shadow and backdrop blur. It is also the only
//! reader of `Theme::blur` besides [`super::blurring`], so no component ever
//! branches on blur itself. With blur off, every layer is an opaque `popover`
//! fill with the same text contrast.
//!
//! ```ignore
//! div().glass(cx).child("floating control")
//! div().popover_surface(cx).child("menu")
//! div().bar_surface(cx).child("footing")
//! ```

use gpui::prelude::*;
use gpui::{App, BoxShadow, point, px};

use super::{blurring, popover_fill};
use crate::theme::ThemeContextExt as _;

/// Vertical offset of the drop shadow of a floating surface. Not scaled: the
/// shadow is a fixed visual cue, not a layout size.
const SHADOW_OFFSET_Y: f32 = 4.0;
/// Blur radius of the drop shadow of a floating surface.
const SHADOW_BLUR: f32 = 16.0;

/// The frosted looks of a surface over what it floats on.
pub trait Glass: Styled + Sized {
    /// Layer `glass`: a control that floats over content. A faint popover fill
    /// over a blur of what it floats on, inside a hairline. Blur off: solid.
    fn glass(self, cx: &App) -> Self {
        let theme = cx.theme();
        let element = self
            .border(px(theme.metrics.border_width))
            .border_color(theme.border);
        if blurring(cx) {
            element
                .bg(theme.popover.alpha(theme.layers.glass_fill))
                .backdrop_blur(theme.layers.glass_blur)
        } else {
            element.bg(theme.popover.alpha(1.0))
        }
    }

    /// Layer `popover`: menus, popovers, tooltips and toasts. Fill, foreground,
    /// hairline, drop shadow and blur. Blur off: opaque fill.
    fn popover_surface(self, cx: &App) -> Self {
        let theme = cx.theme();
        let element = self
            .bg(popover_fill(cx))
            .text_color(theme.popover_foreground)
            .border(px(theme.metrics.border_width))
            .border_color(theme.border)
            .shadow(vec![BoxShadow {
                color: theme.shadow,
                offset: point(px(0.0), px(SHADOW_OFFSET_Y)),
                blur_radius: px(SHADOW_BLUR),
                spread_radius: px(0.0),
                inset: false,
            }]);
        element.frost(cx)
    }

    /// Layer `bar`: chrome that stays over scrolling content (footing row,
    /// floating toolbars, sticky headers). A wide, saturated blur mixed most of
    /// the way to the popover color at the window's own opacity. The caller
    /// picks which edge gets the hairline; only its color is set here. Blur
    /// off: opaque fill.
    fn bar_surface(self, cx: &App) -> Self {
        let theme = cx.theme();
        let element = self.border_color(theme.border);
        if blurring(cx) {
            element
                .backdrop_blur(theme.layers.bar_blur)
                .backdrop_saturate(theme.layers.bar_saturation)
                .backdrop_tint(theme.popover.alpha(theme.opacity), theme.layers.bar_fill)
        } else {
            element.bg(theme.popover.alpha(1.0))
        }
    }

    /// Layer `scrim`: the full-window fill behind a modal, with an optional
    /// blur (`Layers::scrim_blur`, zero means none).
    fn scrim_surface(self, cx: &App) -> Self {
        let theme = cx.theme();
        let element = self.bg(theme.scrim);
        if blurring(cx) && theme.layers.scrim_blur > px(0.0) {
            element.backdrop_blur(theme.layers.scrim_blur)
        } else {
            element
        }
    }

    /// Blurs what is behind the element by the glass width and nothing more,
    /// for a fill that is already translucent. No-op when blur is off.
    fn frost(self, cx: &App) -> Self {
        if blurring(cx) {
            self.backdrop_blur(cx.theme().layers.glass_blur)
        } else {
            self
        }
    }
}

impl<T: Styled> Glass for T {}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, div};

    use super::*;
    use crate::theme::{Theme, ThemeState};

    fn with_blur(cx: &mut TestAppContext, blur: bool) {
        cx.update(|cx| {
            let mut theme = Theme::light();
            theme.blur = blur;
            cx.set_global(ThemeState::new(theme));
        });
    }

    #[test]
    fn blur_on_frosts_each_layer() {
        let mut cx = TestAppContext::single();
        with_blur(&mut cx, true);
        cx.update(|cx| {
            let layers = cx.theme().layers.clone();
            let mut glass = div().glass(cx);
            assert_eq!(glass.style().backdrop_blur, Some(layers.glass_blur));
            let mut popover = div().popover_surface(cx);
            assert_eq!(popover.style().backdrop_blur, Some(layers.glass_blur));
            let mut bar = div().bar_surface(cx);
            assert_eq!(bar.style().backdrop_blur, Some(layers.bar_blur));
            assert_eq!(bar.style().backdrop_saturation, Some(layers.bar_saturation));
        });
    }

    #[test]
    fn blur_off_is_solid_and_never_blurs() {
        let mut cx = TestAppContext::single();
        with_blur(&mut cx, false);
        cx.update(|cx| {
            for mut element in [
                div().glass(cx),
                div().popover_surface(cx),
                div().bar_surface(cx),
                div().scrim_surface(cx),
            ] {
                assert_eq!(element.style().backdrop_blur, None);
                assert!(element.style().background.is_some());
            }
            assert_eq!(popover_fill(cx).a, 1.0);
        });
    }
}
