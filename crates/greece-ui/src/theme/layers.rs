//! Layer tunables: fill opacity, blur radius and scrim of the floating layers.
//!
//! Responsibility: hold the numbers of section 7.3 of the design plan. The
//! layer *colors* are theme tokens; this struct only tunes how much of them
//! a layer keeps and how strongly it blurs what is behind it.

use gpui::{Pixels, px};

/// Fill and blur settings of the translucent layers.
#[derive(Clone, Debug, PartialEq)]
pub struct Layers {
    /// Share of the popover color a glass control keeps over what it blurs.
    pub glass_fill: f32,
    /// Backdrop blur radius of glass controls.
    pub glass_blur: Pixels,
    /// Share of the popover color kept by menus, popovers and toasts.
    pub popover_fill: f32,
    /// Share of the popover color kept by bars.
    pub bar_fill: f32,
    /// Backdrop blur radius of bars.
    pub bar_blur: Pixels,
    /// Backdrop saturation of bars. The pinned GPUI has no such effect, so
    /// this value is stored for a later renderer and not applied yet.
    pub bar_saturation: f32,
    /// Backdrop blur radius behind a modal scrim. Zero means no blur.
    pub scrim_blur: Pixels,
}

impl Default for Layers {
    fn default() -> Self {
        Self {
            glass_fill: 0.2,
            glass_blur: px(8.0),
            popover_fill: 0.82,
            bar_fill: 0.85,
            bar_blur: px(18.0),
            bar_saturation: 1.8,
            scrim_blur: px(0.0),
        }
    }
}
