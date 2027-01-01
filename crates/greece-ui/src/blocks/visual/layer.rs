//! Visual block `Layer`: the eight z-levels of plan 7.3 as one type.
//!
//! Responsibility: pick fill, foreground, border and shadow of a surface, so
//! no component does it by hand. The blurred layers go through [`Glass`], so
//! blur-off is decided in one place.

use gpui::{App, Hsla, Styled, px};

use crate::surface::Glass;
use crate::theme::{Theme, ThemeContextExt as _};

/// A z-level a surface sits on.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum Layer {
    /// Window background and main content.
    #[default]
    Page,
    /// Cards, panels, nav.
    Surface,
    /// Buttons, selects, chips.
    Control,
    /// Text fields, segmented tracks, off switches.
    Ground,
    /// Footing row, floating toolbars, sticky headers.
    Bar,
    /// Controls that float over content.
    Glass,
    /// Menus, popovers, tooltips, toasts.
    Popover,
    /// Behind modals.
    Scrim,
    /// No fill and no border: the element sits on what holds it.
    Clear,
}

impl Layer {
    /// Fill, foreground, border and shadow of the layer on `el`.
    pub fn paint<E: Styled>(self, el: E, cx: &App) -> E {
        let theme = cx.theme();
        let hairline = px(theme.metrics.border_width);
        let el = el.text_color(self.foreground(theme));
        match self {
            Self::Page => el.bg(theme.background.opacity(theme.opacity)),
            Self::Surface => el.bg(theme.surface).border(hairline).border_color(theme.border),
            Self::Control => el.bg(theme.control),
            Self::Ground => el
                .bg(theme.control_quiet)
                .border(hairline)
                .border_color(theme.border),
            Self::Bar => el.bar_surface(cx),
            Self::Glass => el.glass(cx),
            Self::Popover => el.popover_surface(cx),
            Self::Scrim => el.scrim_surface(cx),
            Self::Clear => el,
        }
    }

    /// Text color that reads on the layer.
    pub fn foreground(self, theme: &Theme) -> Hsla {
        match self {
            Self::Bar | Self::Glass | Self::Popover => theme.popover_foreground,
            _ => theme.text_primary,
        }
    }

    /// Whether the layer floats over other content.
    pub fn is_floating(self) -> bool {
        matches!(self, Self::Glass | Self::Popover)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, div};

    use super::*;
    use crate::theme::ThemeState;

    fn setup(cx: &mut TestAppContext, blur: bool) {
        cx.update(|cx| {
            let mut theme = Theme::light();
            theme.blur = blur;
            cx.set_global(ThemeState::new(theme));
        });
    }

    #[test]
    fn every_layer_has_a_fill() {
        let mut cx = TestAppContext::single();
        for blur in [true, false] {
            setup(&mut cx, blur);
            cx.update(|cx| {
                for l in [
                    Layer::Page,
                    Layer::Surface,
                    Layer::Control,
                    Layer::Ground,
                    Layer::Bar,
                    Layer::Glass,
                    Layer::Popover,
                    Layer::Scrim,
                ] {
                    let mut el = l.paint(div(), cx);
                    let filled = el.style().background.is_some()
                        || el.style().backdrop_tint.is_some();
                    assert!(filled, "{l:?} blur={blur}");
                }
            });
        }
    }

    #[test]
    fn clear_has_no_fill_and_no_border() {
        let mut cx = TestAppContext::single();
        setup(&mut cx, true);
        cx.update(|cx| {
            let mut el = Layer::Clear.paint(div(), cx);
            let style = el.style();
            assert!(style.background.is_none() && style.backdrop_tint.is_none());
            assert_eq!(style.border_color, None);
        });
    }

    #[test]
    fn blur_off_never_blurs() {
        let mut cx = TestAppContext::single();
        setup(&mut cx, false);
        cx.update(|cx| {
            for l in [Layer::Bar, Layer::Glass, Layer::Popover, Layer::Scrim] {
                assert_eq!(l.paint(div(), cx).style().backdrop_blur, None, "{l:?}");
            }
        });
    }

    #[test]
    fn only_glass_and_popover_float() {
        assert!(Layer::Popover.is_floating() && Layer::Glass.is_floating());
        assert!(!Layer::Bar.is_floating() && !Layer::Surface.is_floating());
    }
}
