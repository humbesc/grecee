//! Demos of the Window controls group (owner: agent 20).
//!
//! States of plan 14.8: both styles, maximized (restore glyph), close only,
//! short and live. A press changes a readout instead of the demo window.
//! The buttons sit on a title-bar colored strip, the layer they are made for.

use crate::state::keyed_state;
use greece::gpui::{
    AnyElement, App, IntoElement, ParentElement, Styled, Window, WindowButton, div, px,
};
use greece::{Msg, ThemeContextExt as _, WindowButtonStyle, WindowButtons};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow};

const DONE: Status = Status::Done;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![Entry {
        name: "WindowButtons",
        group: Group::WindowControls,
        status: DONE,
        agent: 20,
        demo: window_buttons,
    }]
}

/// A title-bar colored strip holding `child`.
fn strip(cx: &App, child: impl IntoElement) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_row()
        .justify_end()
        .items_center()
        .h(px(theme.metrics.control_height_md))
        .px(px(theme.metrics.spacing_2))
        .bg(theme.title_bar)
        .border_b(px(theme.metrics.border_width))
        .border_color(theme.title_bar_border)
        .child(child)
}

fn window_buttons(window: &mut Window, cx: &mut App) -> AnyElement {
    let live = keyed_state(window, "wc-live", cx, |_, _| None::<WindowButton>);
    let last = *live.read(cx);
    let readout = match last {
        Some(button) => Msg::key("gallery-wc-readout").arg("button", button.id()),
        None => Msg::key("gallery-wc-readout-none"),
    };
    let base = |id: &'static str| WindowButtons::new(id).native_areas(false);
    let states = StateRow::new()
        .state("gallery-wc-state-caption", strip(cx, base("wc-caption")))
        .state(
            "gallery-wc-state-caption-maximized",
            strip(cx, base("wc-max").maximized(true)),
        )
        .state(
            "gallery-wc-state-caption-close-only",
            strip(cx, base("wc-close").buttons([WindowButton::Close])),
        )
        .state(
            "gallery-wc-state-lights",
            strip(
                cx,
                base("wc-lights").style(WindowButtonStyle::TrafficLights),
            ),
        )
        .state(
            "gallery-wc-state-lights-close-only",
            strip(
                cx,
                base("wc-lights-close")
                    .style(WindowButtonStyle::TrafficLights)
                    .buttons([WindowButton::Close]),
            ),
        )
        .state(
            "gallery-wc-state-short",
            strip(cx, base("wc-short").height(px(24.0))),
        )
        .state(
            "gallery-wc-state-live",
            div()
                .flex()
                .flex_col()
                .child(strip(
                    cx,
                    base("wc-live").on_press(move |button, _, cx| {
                        live.update(cx, |v, cx| {
                            *v = Some(button);
                            cx.notify();
                        })
                    }),
                ))
                .child(
                    div()
                        .text_size(px(cx.theme().metrics.font_size_sm))
                        .text_color(cx.theme().text_secondary)
                        .child(readout.resolve()),
                ),
        );
    DemoFrame::new("WindowButtons", DONE)
        .child(states)
        .child(Note::new("gallery-wc-note"))
        .into_any_element()
}
