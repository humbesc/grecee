//! Demos of the Layers group (owner: agent 1).
//!
//! The `Layers` entry already shows every color token as a swatch, so the
//! light and dark palettes can be reviewed by eye (Step 0 item 7). The other
//! entries are Step 0 placeholders.

use greece::gpui::{
    AnyElement, App, IntoElement, ParentElement, SharedString, Styled, Window, div, px,
};
use greece::{Theme, ThemeContextExt as _};

use crate::catalog::{Entry, Group, Status};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry {
            name: "Layers",
            group: Group::Layers,
            status: Status::InProgress,
            agent: 1,
            demo: token_swatches,
        },
        Entry::planned("Glass", Group::Layers, 1),
        Entry::planned("Themed", Group::Layers, 1),
        Entry::planned("Smooth", Group::Layers, 1),
        Entry::planned("Occluder", Group::Layers, 1),
    ]
}

/// One swatch per color token of the active theme, over a checkerboard-free
/// plain page so translucent tokens read against the page color.
fn token_swatches(_window: &mut Window, cx: &mut App) -> AnyElement {
    let theme: Theme = cx.theme().clone();
    let metrics = &theme.metrics;
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(metrics.spacing_2))
        .children(theme.tokens().into_iter().map(|(name, color)| {
            div()
                .flex()
                .flex_col()
                .w(px(140.0))
                .gap(px(metrics.spacing_1))
                .child(
                    div()
                        .h(px(metrics.control_height_md))
                        .bg(color)
                        .border(px(metrics.border_width))
                        .border_color(theme.border)
                        .rounded(px(metrics.radius_sm)),
                )
                .child(
                    div()
                        .text_size(px(metrics.font_size_xs))
                        .text_color(theme.text_secondary)
                        .child(SharedString::from(name)),
                )
        }))
        .into_any_element()
}
