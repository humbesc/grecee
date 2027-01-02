//! Demos of the Slider group (owner: agent 10).
//!
//! One demo per component, each with the states of plan 14.8: start, middle,
//! end, stepped, with a bubble, disabled, a narrow and a wide slider, a live
//! readout of the value the caller holds, and a note naming the keys that
//! work. Neither component is translucent, so there is no surface stage.

use crate::state::keyed_state;
use greece::gpui::{AnyElement, App, Entity, IntoElement, ParentElement, Styled, Window, div, px};
use greece::{Msg, RangeSlider, Slider, ThemeContextExt as _};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow};

const DONE: Status = Status::Done;

/// Width of the slider in each state cell.
const CELL: f32 = 240.0;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    let entry = |name, demo| Entry {
        name,
        group: Group::Slider,
        status: DONE,
        agent: 10,
        demo,
    };
    vec![entry("Slider", slider), entry("RangeSlider", range_slider)]
}

/// A value the demo keeps across frames, so controlled behavior is visible.
fn held<T: Clone + 'static>(
    window: &mut Window,
    cx: &mut App,
    key: &'static str,
    start: T,
) -> (Entity<T>, T) {
    let state = keyed_state(window, key, cx, move |_, _| start);
    let value = state.read(cx).clone();
    (state, value)
}

/// A slider cell of fixed width, so each state lines up.
fn cell(width: f32, child: impl IntoElement) -> impl IntoElement {
    div().w(px(width)).child(child)
}

fn readout(cx: &App, msg: Msg) -> AnyElement {
    let theme = cx.theme();
    div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(msg.resolve())
        .into_any_element()
}

fn label() -> Msg {
    Msg::key("gallery-slider-label")
}

fn slider(window: &mut Window, cx: &mut App) -> AnyElement {
    let (live, value) = held(window, cx, "sl-live", 40.0_f32);
    let base = |id: &'static str, v: f32| {
        Slider::new(id, v)
            .label(label())
            .range(0.0, 100.0)
            .step(1.0)
    };
    let states = StateRow::new()
        .state(
            "gallery-slider-state-start",
            cell(CELL, base("sl-start", 0.0)),
        )
        .state(
            "gallery-slider-state-middle",
            cell(CELL, base("sl-mid", 50.0)),
        )
        .state(
            "gallery-slider-state-end",
            cell(CELL, base("sl-end", 100.0)),
        )
        .state(
            "gallery-slider-state-stepped",
            cell(CELL, base("sl-step", 30.0).step(10.0).page_step(25.0)),
        )
        .state(
            "gallery-slider-state-bubble",
            div()
                .pt(px(40.0))
                .child(cell(CELL, base("sl-bubble", 65.0).bubble(true))),
        )
        .state(
            "gallery-slider-state-disabled",
            cell(CELL, base("sl-dis", 35.0).disabled(true)),
        )
        .state(
            "gallery-slider-state-short",
            cell(96.0, base("sl-short", 50.0)),
        )
        .state(
            "gallery-slider-state-long",
            cell(480.0, base("sl-long", 50.0)),
        )
        .state(
            "gallery-slider-state-live",
            div()
                .pt(px(40.0))
                .flex()
                .flex_col()
                .child(cell(
                    CELL,
                    base("sl-live", value)
                        .bubble(true)
                        .on_change(move |next, _, cx| {
                            live.update(cx, |v, cx| {
                                *v = next;
                                cx.notify();
                            })
                        }),
                ))
                .child(readout(
                    cx,
                    Msg::key("gallery-slider-readout").arg("value", value.to_string()),
                )),
        );
    DemoFrame::new("Slider", DONE)
        .child(states)
        .child(Note::new("gallery-slider-note-slider"))
        .into_any_element()
}

fn range_slider(window: &mut Window, cx: &mut App) -> AnyElement {
    let (live, (low, high)) = held(window, cx, "rs-live", (20.0_f32, 70.0_f32));
    let base = |id: &'static str, low: f32, high: f32| {
        RangeSlider::new(id, low, high)
            .label(label())
            .range(0.0, 100.0)
            .step(1.0)
    };
    let states = StateRow::new()
        .state(
            "gallery-slider-state-middle",
            cell(CELL, base("rs-mid", 25.0, 75.0)),
        )
        .state(
            "gallery-slider-state-range-stacked",
            cell(CELL, base("rs-stack", 50.0, 50.0)),
        )
        .state(
            "gallery-slider-state-range",
            div()
                .pt(px(40.0))
                .child(cell(CELL, base("rs-bubble", 10.0, 90.0).bubble(true))),
        )
        .state(
            "gallery-slider-state-range-disabled",
            cell(CELL, base("rs-dis", 30.0, 60.0).disabled(true)),
        )
        .state(
            "gallery-slider-state-short",
            cell(96.0, base("rs-short", 20.0, 80.0)),
        )
        .state(
            "gallery-slider-state-long",
            cell(480.0, base("rs-long", 20.0, 80.0)),
        )
        .state(
            "gallery-slider-state-live",
            div()
                .pt(px(40.0))
                .flex()
                .flex_col()
                .child(cell(
                    CELL,
                    base("rs-live", low, high)
                        .bubble(true)
                        .on_change(move |l, h, _, cx| {
                            live.update(cx, |v, cx| {
                                *v = (l, h);
                                cx.notify();
                            })
                        }),
                ))
                .child(readout(
                    cx,
                    Msg::key("gallery-slider-readout-range")
                        .arg("low", low.to_string())
                        .arg("high", high.to_string()),
                )),
        );
    DemoFrame::new("RangeSlider", DONE)
        .child(states)
        .child(Note::new("gallery-slider-note-range"))
        .into_any_element()
}
