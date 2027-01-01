//! Demos of the Layers group (owner: agent 1).
//!
//! Every surface component is shown on a busy stage (section 14.8), with the
//! blur-on state beside the solid fallback. Blur off is produced by wrapping
//! the sample in `Themed` with `blur = false`.

use greece::gpui::{
    AnyElement, App, Div, InteractiveElement as _, IntoElement, ParentElement, SharedString,
    Styled, Window, div, px,
};
use greece::ui::surface::{Glass as _, Occluder, Smooth as _, Themed};
use greece::{Msg, Rounding, Theme, ThemeContextExt as _};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow, SurfaceStage};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    let done = |name, demo| Entry {
        name,
        group: Group::Layers,
        status: Status::Done,
        agent: 1,
        demo,
    };
    vec![
        Entry {
            name: "Layers",
            group: Group::Layers,
            status: Status::Done,
            agent: 1,
            demo: layer_demo,
        },
        done("Glass", layer_demo),
        done("Themed", themed_demo),
        done("Smooth", smooth_demo),
        done("Occluder", occluder_demo),
    ]
}

/// A sample box with a short and a long line of text.
fn sample(cx: &App, label: &'static str) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap(px(theme.metrics.spacing_1))
        .p(px(theme.metrics.spacing_2))
        .w(px(180.0))
        .text_color(theme.popover_foreground)
        .smooth(px(theme.metrics.radius_md))
        .child(Msg::key(label).resolve())
        .child(Msg::key("gallery-layers-sample-short").resolve())
        .child(Msg::key("gallery-layers-sample-long").resolve())
}

/// The four layers over the stage, with blur on or off.
fn layer_row(cx: &App) -> impl IntoElement {
    StateRow::new()
        .state(
            "gallery-layers-state-glass",
            SurfaceStage::new().child(sample(cx, "gallery-layers-state-glass").glass(cx)),
        )
        .state(
            "gallery-layers-state-popover",
            SurfaceStage::new()
                .child(sample(cx, "gallery-layers-state-popover").popover_surface(cx)),
        )
        .state(
            "gallery-layers-state-bar",
            SurfaceStage::new().child(sample(cx, "gallery-layers-state-bar").bar_surface(cx)),
        )
        .state(
            "gallery-layers-state-scrim",
            SurfaceStage::new().child(sample(cx, "gallery-layers-state-scrim").scrim_surface(cx)),
        )
}

/// Glass, popover, bar and scrim, blur on and blur off, then the token swatches.
fn layer_demo(_window: &mut Window, cx: &mut App) -> AnyElement {
    let mut solid = cx.theme().clone();
    solid.blur = false;
    let metrics = cx.theme().metrics.clone();
    DemoFrame::new("Glass", Status::Done)
        .child(Note::new("gallery-layers-glass-note"))
        .child(Note::new("gallery-layers-state-blur-on"))
        .child(layer_row(cx))
        .child(Note::new("gallery-layers-state-blur-off"))
        .child(Themed::new(solid, div().child(layer_row(cx))))
        .child(Note::new("gallery-layers-tokens-note"))
        .child(div().mt(px(metrics.spacing_2)).child(token_swatches(cx)))
        .into_any_element()
}

/// A card in the theme it is drawn in, with its accent color as a readout.
fn theme_card(cx: &App, label: &'static str) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap(px(theme.metrics.spacing_1))
        .p(px(theme.metrics.spacing_3))
        .bg(theme.surface)
        .text_color(theme.text_primary)
        .border(px(theme.metrics.border_width))
        .border_color(theme.border)
        .smooth(px(theme.metrics.radius_md))
        .child(Msg::key(label).resolve())
        .child(
            div()
                .h(px(theme.metrics.control_height_sm))
                .bg(theme.accent)
                .smooth(px(theme.metrics.radius_sm)),
        )
        .child(
            Msg::key("gallery-layers-themed-readout")
                .arg("color", format!("{:?}", theme.accent))
                .resolve(),
        )
}

/// A card in the window theme beside a `Themed` card in the opposite one.
fn themed_demo(_window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let opposite = if theme.background == Theme::dark().background {
        Theme::light()
    } else {
        Theme::dark()
    };
    let gap = px(theme.metrics.spacing_3);
    DemoFrame::new("Themed", Status::Done)
        .child(Note::new("gallery-layers-themed-note"))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(gap)
                .child(theme_card(cx, "gallery-layers-themed-window"))
                .child(Themed::new(
                    opposite,
                    div().child(theme_card(cx, "gallery-layers-themed-inside")),
                )),
        )
        .into_any_element()
}

/// Round and smooth corners for each rounding setting.
fn smooth_demo(_window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let mut row = StateRow::new();
    for (rounding, label) in [
        (Rounding::Square, "gallery-layers-rounding-square"),
        (Rounding::Subtle, "gallery-layers-rounding-subtle"),
        (Rounding::Rounded, "gallery-layers-rounding-rounded"),
        (Rounding::Round, "gallery-layers-rounding-round"),
    ] {
        let radius = px(theme.metrics.with_rounding(rounding).radius_lg);
        let tile = |text: &'static str, smooth: bool| {
            let base = div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(96.0))
                .h(px(64.0))
                .bg(theme.accent)
                .text_color(theme.accent_foreground)
                .child(Msg::key(text).resolve());
            if smooth {
                base.smooth(radius)
            } else {
                base.rounded(radius)
            }
        };
        row = row.state(
            label,
            div()
                .flex()
                .flex_row()
                .gap(px(theme.metrics.spacing_2))
                .child(tile("gallery-layers-smooth-round", false))
                .child(tile("gallery-layers-smooth-smooth", true)),
        );
    }
    DemoFrame::new("Smooth", Status::Done)
        .child(Note::new("gallery-layers-smooth-note"))
        .child(row)
        .into_any_element()
}

/// A box that highlights on hover, with an occluder over its right half.
fn occluder_demo(_window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let hover = theme.row_hover;
    let border = theme.border;
    let width = px(theme.metrics.border_width);
    let behind = div()
        .id("gallery-occluder-behind")
        .relative()
        .w(px(320.0))
        .h(px(96.0))
        .border(width)
        .border_color(border)
        .hover(move |style| style.bg(hover))
        .child(Msg::key("gallery-layers-occluder-behind").resolve())
        .child(
            Occluder::new("gallery-occluder-front")
                .absolute()
                .right_0()
                .top_0()
                .w(px(160.0))
                .h_full()
                .bg(theme.surface)
                .border(width)
                .border_color(border)
                .child(Msg::key("gallery-layers-occluder-front").resolve()),
        );
    DemoFrame::new("Occluder", Status::Done)
        .child(Note::new("gallery-layers-occluder-note"))
        .child(behind)
        .into_any_element()
}

/// One swatch per color token of the active theme, over a checkerboard-free
/// plain page so translucent tokens read against the page color.
fn token_swatches(cx: &App) -> AnyElement {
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
