//! Demos of the Settings group (owner: agent 22).
//!
//! The panel is shown with the values the caller holds, a live readout of
//! them, and an apply button that installs them through
//! `AppearanceSettings::apply`. The plan's 14.8 states: default, every
//! rounding, and a narrow width.

use crate::state::keyed_state;
use greece::gpui::{
    AnyElement, App, AppContext as _, IntoElement, ParentElement, Styled, Window, div, px,
};
use greece::persistence;
use greece::{
    AppearanceSettings, AppearanceSettingsPanel, Button, Msg, Room, Rounding, RowSize, Switch,
    ThemeChoice, ThemeContextExt as _,
};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow, WidthProbe};

/// The demo's persisted store: `gallery-prefs.json` in the state directory.
///
/// Only the marked fields are saved; a change is written about a second later.
#[derive(Default, greece::macros::Store, greece::macros::Persist)]
#[persist(key = "gallery-prefs")]
pub struct GalleryPrefs {
    /// Button presses, kept across restarts.
    #[persist]
    pub presses: u32,
    /// A switch, kept across restarts.
    #[persist]
    pub flag: bool,
}

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry {
            name: "AppearanceSettingsPanel",
            group: Group::Settings,
            status: Status::Done,
            agent: 22,
            demo: panel,
        },
        Entry {
            name: "PersistedStore",
            group: Group::Settings,
            status: Status::Done,
            agent: 0,
            demo: persisted_store,
        },
    ]
}

/// Runs `f` on the store, then redraws so the readout shows the new value.
fn edit_prefs(cx: &mut App, f: impl FnOnce(&mut GalleryPrefs)) {
    GalleryPrefs::global(cx).update(cx, |prefs, cx| {
        f(prefs);
        cx.notify();
    });
    cx.refresh_windows();
}

/// Deletes the saved file and puts the store back to its defaults.
fn clear_saved_state(cx: &mut App) {
    if let Err(error) = persistence::reset::<GalleryPrefs>(cx) {
        eprintln!("gallery: could not clear saved state: {error:?}");
    }
    edit_prefs(cx, |prefs| *prefs = GalleryPrefs::default());
}

fn persisted_store(_window: &mut Window, cx: &mut App) -> AnyElement {
    let (presses, flag) = {
        let prefs = GalleryPrefs::global(cx);
        let prefs = prefs.read(cx);
        (prefs.presses, prefs.flag)
    };
    let theme = cx.theme();
    let readout = div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(
            Msg::key("gallery-persisted-readout")
                .arg("presses", presses.to_string())
                .arg("flag", flag.to_string())
                .resolve(),
        );
    let controls = div()
        .flex()
        .flex_col()
        .gap(px(theme.metrics.spacing_2))
        .child(
            Button::bare("persisted-press")
                .label("gallery-persisted-press")
                .on_click(|_, _, cx| edit_prefs(cx, |p| p.presses = p.presses.saturating_add(1))),
        )
        .child(
            Switch::new("persisted-flag", flag)
                .label("gallery-persisted-flag")
                .on_change(|next, _, cx| edit_prefs(cx, |p| p.flag = next)),
        )
        .child(
            Button::bare("persisted-clear")
                .label("gallery-persisted-clear")
                .on_click(|_, _, cx| clear_saved_state(cx)),
        );
    let states = StateRow::new()
        .state("gallery-persisted-state-live", controls)
        .state("gallery-persisted-state-readout", readout);
    DemoFrame::new("PersistedStore", Status::Done)
        .child(states)
        .child(Note::new("gallery-persisted-note"))
        .into_any_element()
}

fn panel(window: &mut Window, cx: &mut App) -> AnyElement {
    let held = keyed_state(window, "settings-value", cx, |_, _| {
        AppearanceSettings::default()
    });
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
