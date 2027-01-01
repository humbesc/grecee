//! Demos of the Selects group (owner: agent 17).
//!
//! One demo per component with the states of plan 14.8: chosen, nothing
//! chosen (placeholder), disabled, a long and a short label, a trigger on a
//! busy stage, a narrow width, a live readout of the index the caller holds,
//! and a note naming the keys that work. The library strings live in
//! `select.ftl`, which the shared i18n does not embed yet (see the report).

use greece::blocks::Control as _;
use greece::gpui::{AnyElement, App, Entity, IntoElement, ParentElement, Styled, Window, div, px};
use greece::ui::blocks::Control as _;
use greece::{Dropdown, MenuButton, Msg, OptionCard, Room, ThemeContextExt as _};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow, SurfaceStage, WidthProbe};

/// Options shared by the select demos: keys in `selects.ftl`.
const SIZES: [&str; 4] = [
    "gallery-selects-small",
    "gallery-selects-medium",
    "gallery-selects-large",
    "gallery-selects-long",
];

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    // Temporary: see the module docs.
    let _ = greece::ui::i18n::register_ftl(
        "en-US",
        include_str!("../../../greece-ui/locales/en-US/select.ftl"),
    );
    let done = |name, demo| Entry {
        name,
        group: Group::Selects,
        status: Status::Done,
        agent: 17,
        demo,
    };
    vec![
        done("Dropdown", dropdown),
        done("MenuButton", menu_button),
        done("OptionCard", option_card),
    ]
}

/// The index the demo holds across frames, so controlled behavior is visible.
fn held(
    window: &mut Window,
    cx: &mut App,
    key: &'static str,
    start: Option<usize>,
) -> (Entity<Option<usize>>, Option<usize>) {
    let state = window.use_keyed_state(key, cx, move |_, _| start);
    let value = *state.read(cx);
    (state, value)
}

/// A handler that stores the chosen index in `state`.
fn store(state: &Entity<Option<usize>>) -> impl Fn(usize, &mut Window, &mut App) + 'static {
    let state = state.clone();
    move |index, window, cx| {
        state.update(cx, |v, _| *v = Some(index));
        window.refresh();
    }
}

fn readout(cx: &App, value: Option<usize>) -> AnyElement {
    let theme = cx.theme();
    let text = value.map_or_else(
        || Msg::key("gallery-selects-none").resolve().to_string(),
        |v| v.to_string(),
    );
    div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(
            Msg::key("gallery-selects-readout")
                .arg("value", text)
                .resolve(),
        )
        .into_any_element()
}

fn sizes_dropdown(id: &'static str, selected: Option<usize>) -> Dropdown {
    SIZES
        .iter()
        .fold(Dropdown::new(id, selected), |d, key| d.option(*key))
        .label("gallery-selects-label")
}

fn dropdown(window: &mut Window, cx: &mut App) -> AnyElement {
    let (live, value) = held(window, cx, "dd-live", Some(1));
    let states = StateRow::new()
        .state(
            "gallery-selects-state-live",
            sizes_dropdown("dd-live-ctl", value).on_change(store(&live)),
        )
        .state(
            "gallery-selects-state-placeholder",
            sizes_dropdown("dd-empty", None),
        )
        .state(
            "gallery-selects-state-disabled",
            sizes_dropdown("dd-disabled", Some(0)).disabled(true),
        )
        .state(
            "gallery-selects-state-disabled-option",
            Dropdown::new("dd-dis-opt", Some(0))
                .label("gallery-selects-label")
                .option("gallery-selects-small")
                .disabled_option("gallery-selects-medium")
                .option("gallery-selects-large"),
        )
        .state(
            "gallery-selects-state-long",
            sizes_dropdown("dd-long", Some(3)).max_width(px(220.0)),
        )
        .state(
            "gallery-selects-state-short",
            Dropdown::new("dd-short", Some(0))
                .label("gallery-selects-label")
                .option("gallery-selects-ok"),
        );
    let stage = SurfaceStage::new().child(sizes_dropdown("dd-stage", Some(0)));
    let probe = WidthProbe::new(Room::Narrow).child(sizes_dropdown("dd-narrow", Some(3)));
    DemoFrame::new("Dropdown", Status::Done)
        .child(states)
        .child(stage)
        .child(probe)
        .child(readout(cx, value))
        .child(Note::new("gallery-selects-note-dropdown"))
        .into_any_element()
}

fn sort_button(id: &'static str, selected: Option<usize>) -> MenuButton {
    SIZES.iter().fold(
        MenuButton::new(id, "gallery-selects-caption", selected),
        |b, key| b.option(*key),
    )
}

fn menu_button(window: &mut Window, cx: &mut App) -> AnyElement {
    let (live, value) = held(window, cx, "mb-live", Some(0));
    let states = StateRow::new()
        .state(
            "gallery-selects-state-live",
            sort_button("mb-live-ctl", value).on_change(store(&live)),
        )
        .state(
            "gallery-selects-state-placeholder",
            sort_button("mb-empty", None),
        )
        .state(
            "gallery-selects-state-disabled",
            sort_button("mb-disabled", Some(0)).disabled(true),
        )
        .state(
            "gallery-selects-state-long",
            sort_button("mb-long", Some(3)).max_width(px(220.0)),
        )
        .state(
            "gallery-selects-state-short",
            MenuButton::new("mb-short", "gallery-selects-caption", Some(0))
                .option("gallery-selects-ok"),
        );
    let stage = SurfaceStage::new().child(sort_button("mb-stage", Some(0)));
    let probe = WidthProbe::new(Room::Narrow).child(sort_button("mb-narrow", Some(3)));
    DemoFrame::new("MenuButton", Status::Done)
        .child(states)
        .child(stage)
        .child(probe)
        .child(readout(cx, value))
        .child(Note::new("gallery-selects-note-menu-button"))
        .into_any_element()
}

fn option_card(window: &mut Window, cx: &mut App) -> AnyElement {
    let (live, value) = held(window, cx, "oc-live", Some(0));
    let cards = |prefix: &'static str| {
        [
            "gallery-selects-soft",
            "gallery-selects-round",
            "gallery-selects-sharp",
        ]
        .into_iter()
        .enumerate()
        .map(move |(i, title)| {
            let live = live.clone();
            OptionCard::new((prefix, i), title, value == Some(i))
                .description("gallery-selects-card-hint")
                .in_set(i + 1, 3)
                .on_select(move |window, cx| store(&live)(i, window, cx))
        })
        .collect::<Vec<_>>()
    };
    let mut row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(cx.theme().metrics.spacing_3));
    for card in cards("oc-live-card") {
        row = row.child(
            div()
                .w(px(cx.theme().metrics.control_height_lg * 4.0))
                .child(card),
        );
    }
    let states = StateRow::new()
        .state(
            "gallery-selects-state-selected",
            OptionCard::new("oc-selected", "gallery-selects-soft", true)
                .description("gallery-selects-card-hint"),
        )
        .state(
            "gallery-selects-state-unselected",
            OptionCard::new("oc-unselected", "gallery-selects-soft", false)
                .description("gallery-selects-card-hint"),
        )
        .state(
            "gallery-selects-state-disabled",
            OptionCard::new("oc-disabled", "gallery-selects-soft", false)
                .description("gallery-selects-card-hint")
                .disabled(true),
        )
        .state(
            "gallery-selects-state-long",
            OptionCard::new("oc-long", "gallery-selects-long", false)
                .description("gallery-selects-card-long"),
        )
        .state(
            "gallery-selects-state-short",
            OptionCard::new("oc-short", "gallery-selects-ok", false),
        );
    let stage =
        SurfaceStage::new().child(OptionCard::new("oc-stage", "gallery-selects-soft", true));
    let probe = WidthProbe::new(Room::Narrow).child(row);
    DemoFrame::new("OptionCard", Status::Done)
        .child(states)
        .child(stage)
        .child(probe)
        .child(readout(cx, value))
        .child(Note::new("gallery-selects-note-option-card"))
        .into_any_element()
}
