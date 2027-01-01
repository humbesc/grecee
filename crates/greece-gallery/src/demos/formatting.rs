//! Demos of the Formatting group (owner: agent 19).
//!
//! One demo per component. States of plan 14.8: zero, short, long, very long,
//! a narrow cell, and a width comparison that shows why tabular digits matter.
//! Nothing here is interactive or translucent.

use std::time::Duration;

use greece::gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use greece::{Clock, DurationTotal, Msg, Tabular, grouped};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow};

const DONE: Status = Status::Done;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    let entry = |name, demo| Entry {
        name,
        group: Group::Formatting,
        status: DONE,
        agent: 19,
        demo,
    };
    vec![
        entry("Tabular", tabular),
        entry("Clock", clock),
        entry("DurationTotal", duration_total),
    ]
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn tabular(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let sep = Msg::key("gallery-formatting-group-separator").resolve();
    let states = StateRow::new()
        .state(
            "gallery-formatting-state-narrow-digits",
            Tabular::new(Msg::literal("1111")).id("tab-ones"),
        )
        .state(
            "gallery-formatting-state-wide-digits",
            Tabular::new(Msg::literal("8888")).id("tab-eights"),
        )
        .state(
            "gallery-formatting-state-zero",
            Tabular::new(Msg::literal("0")).id("tab-zero"),
        )
        .state(
            "gallery-formatting-state-grouped",
            Tabular::new(Msg::literal(grouped(1_234_567, &sep))).id("tab-grouped"),
        )
        .state(
            "gallery-formatting-state-negative",
            Tabular::new(Msg::literal(grouped(-9_876, &sep))).id("tab-negative"),
        )
        .state(
            "gallery-formatting-state-narrow-cell",
            div()
                .w(px(48.0))
                .child(Tabular::new(Msg::literal("12345678")).id("tab-cell")),
        );
    DemoFrame::new("Tabular", DONE)
        .child(states)
        .child(Note::new("gallery-formatting-note-tabular"))
        .into_any_element()
}

fn clock(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let states = StateRow::new()
        .state(
            "gallery-formatting-state-zero",
            Clock::new("clock-zero", secs(0)),
        )
        .state(
            "gallery-formatting-state-seconds",
            Clock::new("clock-seconds", secs(7)),
        )
        .state(
            "gallery-formatting-state-minutes",
            Clock::new("clock-minutes", secs(754)),
        )
        .state(
            "gallery-formatting-state-hour",
            Clock::new("clock-hour", secs(3725)),
        )
        .state(
            "gallery-formatting-state-very-long",
            Clock::new("clock-long", secs(100 * 3600 + 59)),
        );
    DemoFrame::new("Clock", DONE)
        .child(states)
        .child(Note::new("gallery-formatting-note-clock"))
        .into_any_element()
}

fn duration_total(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let states = StateRow::new()
        .state(
            "gallery-formatting-state-zero",
            DurationTotal::new("total-zero", secs(0)),
        )
        .state(
            "gallery-formatting-state-seconds",
            DurationTotal::new("total-seconds", secs(1)),
        )
        .state(
            "gallery-formatting-state-minutes",
            DurationTotal::new("total-minutes", secs(754)),
        )
        .state(
            "gallery-formatting-state-hour",
            DurationTotal::new("total-hour", secs(3725)),
        )
        .state(
            "gallery-formatting-state-very-long",
            DurationTotal::new("total-long", secs(100 * 3600 + 59)),
        );
    DemoFrame::new("DurationTotal", DONE)
        .child(states)
        .child(Note::new("gallery-formatting-note-total"))
        .into_any_element()
}
