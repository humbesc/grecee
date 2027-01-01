//! Surface helpers: glass, frosted layers, themed subtrees and occluders.
//!
//! Responsibility: the one place that decides how a layer is painted, so no
//! component branches on blur itself.

use gpui::{App, Hsla};

use crate::theme::ThemeContextExt as _;

mod glass;
mod themed;
mod smooth;
mod occluder;

pub use glass::{Glass};
pub use themed::{Themed};
pub use smooth::{Smooth};
pub use occluder::{Occluder};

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
