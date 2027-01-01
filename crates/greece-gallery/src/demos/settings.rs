//! Demos of the Settings group (owner: agent 22).
//!
//! The panel is shown with the values the caller holds, a live readout of
//! them, and an apply button that installs them through
//! `AppearanceSettings::apply`. The plan's 14.8 states: default, every
//! rounding, and a narrow width.

use greece::gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use greece::{
    AppearanceSettings, AppearanceSettingsPanel, Button, Msg, Room, Rounding, RowSize, ThemeChoice,
    ThemeContextExt as _,
};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow, WidthProbe};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![Entry {
        name: "AppearanceSettingsPanel",
        group: Group::Settings,
        status: Status::Done,
        agent: 22,
        demo: panel,
    }]
}

fn panel(window: &mut Window, cx: &mut App) -> AnyElement {
    let held = window.use_keyed_state("settings-value", cx, |_, _| AppearanceSettings::default());
    let value = *held.read(cx);
    let editor = |id: &'static str, start: AppearanceSettings| {
        let held = held.clone();
        AppearanceSettingsPanel::new(id, start).on_change(move |next, _, cx| {
            held.update(cx, |v, cx| {
                *v = next;
                cx.notify();
            });
        })
    };
    let theme = cx.theme();
    let summary = format!(
        "{:?} / {:.1}x / {:?} / {:?} / {:.2} / blur {} / reduce {} / {:?}",
        value.theme,
        value.scale,
        value.rounding,
        value.row_size,
        value.opacity,
        value.blur,
        value.reduce_motion,
        value.motion_pace
    );
    let live = div()
        .flex()
        .flex_col()
        .gap(px(theme.metrics.spacing_2))
        .child(
            div()
                .text_size(px(theme.metrics.font_size_sm))
                .text_color(theme.text_secondary)
                .child(
                    Msg::key("gallery-settings-readout")
                        .arg("value", summary)
                        .resolve(),
                ),
        )
        .child(
            Button::bare("settings-apply")
                .label("gallery-settings-apply")
                .on_click(move |_, _, cx| value.apply(cx)),
        );
    let preset = |s: AppearanceSettings| div().w(px(360.0)).child(editor("settings-preset", s));
    let states = StateRow::new()
        .state(
            "gallery-settings-state-live",
            div().w(px(420.0)).child(editor("settings-live", value)),
        )
        .state("gallery-settings-state-readout", live)
        .state(
            "gallery-settings-state-extremes",
            preset(AppearanceSettings {
                theme: ThemeChoice::System,
                scale: 2.0,
                rounding: Rounding::Round,
                row_size: RowSize::Spacious,
                ..AppearanceSettings::default()
            }),
        );
    let probe = WidthProbe::new(Room::Tiny).child(editor("settings-tiny", value));
    DemoFrame::new("AppearanceSettingsPanel", Status::Done)
        .child(states)
        .child(probe)
        .child(Note::new("gallery-settings-note"))
        .into_any_element()
}
