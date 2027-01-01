//! Surface helpers: glass, frosted layers, themed subtrees, occluders and
//! the resize handle look.
//!
//! Responsibility: the one place that decides how a layer is painted, so no
//! component branches on blur itself.

use gpui::{App, Hsla};

use crate::theme::ThemeContextExt as _;

mod glass;
mod occluder;
mod resize_handle;
mod smooth;
mod themed;

pub use glass::Glass;
pub use occluder::Occluder;
pub use resize_handle::ResizeHandleStyle;
pub use smooth::Smooth;
pub use themed::Themed;

/// Whether frosted surfaces are painted. The one way to read `Theme::blur`.
pub fn blurring(cx: &App) -> bool {
    cx.theme().blur
}

/// The popover fill: the popover color at the layer alpha, or opaque when
/// blur is off (so text keeps the same contrast without the frost).
pub fn popover_fill(cx: &App) -> Hsla {
    let theme = cx.theme();
    if theme.blur {
        theme.popover.alpha(theme.layers.popover_fill)
    } else {
        theme.popover.alpha(1.0)
    }
}
