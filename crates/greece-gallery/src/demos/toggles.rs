//! Demos of the Toggles group (owner: agent 8).
//!
//! One demo per component, each with the states of plan 14.8: every state,
//! a long and a short label, a live readout of the value the caller holds,
//! and a note naming the keys that work. None of these components is
//! translucent, so there is no surface stage.

use crate::state::keyed_state;
use greece::gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use greece::ui::blocks::Control as _;
use greece::{Checkbox, Msg, Radio, RadioGroup, Switch, ThemeContextExt as _};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow};

const DONE: Status = Status::Done;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    let entry = |name, demo| Entry {
        name,
        group: Group::Toggles,
        status: DONE,
        agent: 8,
        demo,
    };
    vec![
        entry("Checkbox", checkbox),
        entry("Switch", switch),
        entry("Radio", radio),
        entry("RadioGroup", radio_group),
    ]
}

/// A small line of text under a live demo.
fn readout(cx: &App, key: &'static str, value: String) -> AnyElement {
    let theme = cx.theme();
    div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(Msg::key(key).arg("value", value).resolve())
        .into_any_element()
}

/// A value the demo keeps across frames, so controlled behavior is visible.
fn held<T: Clone + 'static>(
    window: &mut Window,
    cx: &mut App,
    key: &'static str,
    start: T,
) -> (greece::gpui::Entity<T>, T) {
    let state = keyed_state(window, key, cx, move |_, _| start);
    let value = state.read(cx).clone();
    (state, value)
}

fn checkbox(window: &mut Window, cx: &mut App) -> AnyElement {
    let (live, value) = held(window, cx, "cb-live", false);
    let label = || Msg::key("gallery-toggles-label");
    let states = StateRow::new()
        .state(
            "gallery-toggles-state-off",
            Checkbox::new("cb-off", false).label(label()),
        )
        .state(
            "gallery-toggles-state-on",
            Checkbox::new("cb-on", true).label(label()),
        )
        .state(
            "gallery-toggles-state-mixed",
            Checkbox::new("cb-mixed", false)
                .indeterminate(true)
                .label(label()),
        )
        .state(
            "gallery-toggles-state-disabled-off",
            Checkbox::new("cb-dis-off", false)
                .disabled(true)
                .label(label()),
        )
        .state(
            "gallery-toggles-state-disabled-on",
            Checkbox::new("cb-dis-on", true)
                .disabled(true)
                .label(label()),
        )
        .state(
            "gallery-toggles-state-short",
            Checkbox::new("cb-short", true).label("gallery-toggles-label-short"),
        )
        .state(
            "gallery-toggles-state-long",
            div()
                .w(px(260.0))
                .child(Checkbox::new("cb-long", false).label("gallery-toggles-label-long")),
        )
        .state(
            "gallery-toggles-state-live",
            div()
                .flex()
                .flex_col()
                .child(Checkbox::new("cb-live", value).label(label()).on_change(
                    move |next, _, cx| {
                        live.update(cx, |v, cx| {
                            *v = next;
                            cx.notify();
                        })
                    },
                ))
                .child(readout(
                    cx,
                    "gallery-toggles-readout-bool",
                    value.to_string(),
                )),
        );
    DemoFrame::new("Checkbox", DONE)
        .child(states)
        .child(Note::new("gallery-toggles-note-checkbox"))
        .into_any_element()
}

fn switch(window: &mut Window, cx: &mut App) -> AnyElement {
    let (live, value) = held(window, cx, "sw-live", false);
    let label = || Msg::key("gallery-toggles-label");
    let states = StateRow::new()
        .state(
            "gallery-toggles-state-off",
            Switch::new("sw-off", false).label(label()),
        )
        .state(
            "gallery-toggles-state-on",
            Switch::new("sw-on", true).label(label()),
        )
        .state(
            "gallery-toggles-state-disabled-off",
            Switch::new("sw-dis-off", false)
                .disabled(true)
                .label(label()),
        )
        .state(
            "gallery-toggles-state-disabled-on",
            Switch::new("sw-dis-on", true).disabled(true).label(label()),
        )
        .state(
            "gallery-toggles-state-short",
            Switch::new("sw-short", true).label("gallery-toggles-label-short"),
        )
        .state(
            "gallery-toggles-state-long",
            div()
                .w(px(300.0))
                .child(Switch::new("sw-long", false).label("gallery-toggles-label-long")),
        )
        .state(
            "gallery-toggles-state-live",
            div()
                .flex()
                .flex_col()
                .child(Switch::new("sw-live", value).label(label()).on_change(
                    move |next, _, cx| {
                        live.update(cx, |v, cx| {
                            *v = next;
                            cx.notify();
                        })
                    },
                ))
                .child(readout(
                    cx,
                    "gallery-toggles-readout-bool",
                    value.to_string(),
                )),
        );
    DemoFrame::new("Switch", DONE)
        .child(states)
        .child(Note::new("gallery-toggles-note-switch"))
        .into_any_element()
}

fn radio(window: &mut Window, cx: &mut App) -> AnyElement {
    let (live, value) = held(window, cx, "radio-live", false);
    let label = || Msg::key("gallery-toggles-label");
    let states = StateRow::new()
        .state(
            "gallery-toggles-state-off",
            Radio::new("rd-off", false).label(label()),
        )
        .state(
            "gallery-toggles-state-on",
            Radio::new("rd-on", true).label(label()),
        )
        .state(
            "gallery-toggles-state-disabled-off",
            Radio::new("rd-dis-off", false)
                .disabled(true)
                .label(label()),
        )
        .state(
            "gallery-toggles-state-disabled-on",
            Radio::new("rd-dis-on", true).disabled(true).label(label()),
        )
        .state(
            "gallery-toggles-state-short",
            Radio::new("rd-short", true).label("gallery-toggles-label-short"),
        )
        .state(
            "gallery-toggles-state-long",
            div()
                .w(px(260.0))
                .child(Radio::new("rd-long", false).label("gallery-toggles-label-long")),
        )
        .state(
            "gallery-toggles-state-live",
            div()
                .flex()
                .flex_col()
                .child(
                    Radio::new("rd-live", value)
                        .label(label())
                        .on_select(move |_, cx| {
                            live.update(cx, |v, cx| {
                                *v = true;
                                cx.notify();
                            })
                        }),
                )
                .child(readout(
                    cx,
                    "gallery-toggles-readout-bool",
                    value.to_string(),
                )),
        );
    DemoFrame::new("Radio", DONE)
        .child(states)
        .child(Note::new("gallery-toggles-note-radio"))
        .into_any_element()
}

/// A live group: the caller holds the index and the readout shows it.
fn live_group(
    window: &mut Window,
    cx: &mut App,
    key: &'static str,
    start: Option<usize>,
    build: impl FnOnce(RadioGroup) -> RadioGroup,
) -> AnyElement {
    let (state, value) = held(window, cx, key, start);
    let group = RadioGroup::new(key, value)
        .label("gallery-toggles-group-name")
        .option("gallery-toggles-option-small")
        .option("gallery-toggles-option-medium")
        .option("gallery-toggles-option-large")
        .on_change(move |index, _, cx| {
            state.update(cx, |v, cx| {
                *v = Some(index);
                cx.notify();
            })
        });
    div()
        .flex()
        .flex_col()
        .child(build(group))
        .child(readout(
            cx,
            "gallery-toggles-readout-index",
            value.map_or_else(|| "-".to_string(), |i| i.to_string()),
        ))
        .into_any_element()
}

fn radio_group(window: &mut Window, cx: &mut App) -> AnyElement {
    let vertical = live_group(window, cx, "rg-vertical", Some(1), |g| g);
    let horizontal = live_group(window, cx, "rg-horizontal", Some(0), RadioGroup::horizontal);
    let none = live_group(window, cx, "rg-none", None, |g| g);
    let disabled_option = RadioGroup::new("rg-dis-option", Some(0))
        .label("gallery-toggles-group-name")
        .option("gallery-toggles-option-small")
        .disabled_option("gallery-toggles-option-medium")
        .option("gallery-toggles-option-large")
        .on_change(|_, _, _| {});
    let disabled = RadioGroup::new("rg-disabled", Some(1))
        .label("gallery-toggles-group-name")
        .disabled(true)
        .option("gallery-toggles-option-small")
        .option("gallery-toggles-option-medium");
    let long = RadioGroup::new("rg-long", Some(0))
        .label("gallery-toggles-group-name")
        .option("gallery-toggles-option-small")
        .option("gallery-toggles-option-long");
    let states = StateRow::new()
        .state("gallery-toggles-group-vertical", vertical)
        .state("gallery-toggles-group-horizontal", horizontal)
        .state("gallery-toggles-group-none", none)
        .state("gallery-toggles-group-disabled-option", disabled_option)
        .state("gallery-toggles-group-disabled", disabled)
        .state("gallery-toggles-state-long", div().w(px(260.0)).child(long));
    DemoFrame::new("RadioGroup", DONE)
        .child(states)
        .child(Note::new("gallery-toggles-note-radio"))
        .into_any_element()
}
