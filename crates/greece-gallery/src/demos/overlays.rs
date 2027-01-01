//! Demos of the Overlays group (owner: agent 11).
//!
//! One demo per component with the states of plan 14.8: plain, checked,
//! disabled, destructive, submenu, long and short labels, on a busy stage, at a
//! narrow width, a live readout of what the caller holds, and a note naming
//! the keys that work.

use greece::gpui::{
    AnyElement, App, Entity, IntoElement, ParentElement, SharedString, Styled, Window, div, px,
};
use greece::{
    Button, Menu, MenuItem, Msg, Placement, Popover, Popovers, Popup, Room, ThemeContextExt as _,
    Tipped as _, Tooltip,
};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow, SurfaceStage, WidthProbe};

const DONE: Status = Status::Done;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    let entry = |name, demo| Entry {
        name,
        group: Group::Overlays,
        status: DONE,
        agent: 11,
        demo,
    };
    vec![
        entry("Popover", popover),
        entry("Popup", popup),
        entry("Menu", menu),
        entry("Tooltip", tooltip),
    ]
}

/// The last picked row of a demo, held across frames for the live readouts.
type Picked = Entity<SharedString>;

/// Gets the held pick for `key`. Call it in render only: `use_keyed_state`
/// panics inside an event handler, so handlers get the entity instead.
fn held(window: &mut Window, cx: &mut App, key: &'static str) -> Picked {
    window.use_keyed_state(key, cx, |_, _| SharedString::default())
}

fn readout(cx: &App, label: &'static str, value: &SharedString) -> AnyElement {
    let theme = cx.theme();
    div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(Msg::key(label).arg("value", value.to_string()).resolve())
        .into_any_element()
}

/// A menu row that writes its own id into `picked`.
fn row(id: &'static str, label: &'static str, picked: &Picked) -> MenuItem {
    let picked = picked.clone();
    MenuItem::new(id, label).on_select(move |window, cx| {
        picked.update(cx, |v, _| *v = id.into());
        window.refresh();
    })
}

fn plain_menu(id: &'static str, key: &Picked) -> Menu {
    Menu::new(id)
        .close_on_outside_click(false)
        .heading("gallery-overlays-menu-heading")
        .item(row("copy", "gallery-overlays-menu-copy", key).shortcut(Msg::literal("Ctrl+C")))
        .item(row("paste", "gallery-overlays-menu-paste", key).shortcut(Msg::literal("Ctrl+V")))
        .separator()
        .item(row("delete", "gallery-overlays-menu-delete", key).destructive(true))
}

fn menu(window: &mut Window, cx: &mut App) -> AnyElement {
    let key = &held(window, cx, "menu-picked");
    let picked = key.read(cx).clone();
    let states = StateRow::new()
        .state(
            "gallery-overlays-state-plain",
            plain_menu("menu-plain", key),
        )
        .state(
            "gallery-overlays-state-checks",
            Menu::new("menu-checks")
                .close_on_outside_click(false)
                .item(row("wrap", "gallery-overlays-menu-wrap", key).checked(true))
                .item(row("ruler", "gallery-overlays-menu-ruler", key).checked(false))
                .item(row("locked", "gallery-overlays-menu-locked", key).disabled(true)),
        )
        .state(
            "gallery-overlays-state-submenu",
            Menu::new("menu-sub")
                .close_on_outside_click(false)
                .item(row("new", "gallery-overlays-menu-new", key))
                .item(
                    MenuItem::new("share", "gallery-overlays-menu-share")
                        .submenu_item(row("mail", "gallery-overlays-menu-mail", key))
                        .submenu_item(row("link", "gallery-overlays-menu-link", key)),
                ),
        )
        .state(
            "gallery-overlays-state-long",
            Menu::new("menu-long")
                .close_on_outside_click(false)
                .item(
                    row("long", "gallery-overlays-menu-long", key)
                        .shortcut(Msg::literal("Ctrl+Shift+Alt+L")),
                ),
        )
        .state(
            "gallery-overlays-state-short",
            Menu::new("menu-short")
                .close_on_outside_click(false)
                .item(row("ok", "gallery-overlays-menu-ok", key)),
        );
    let stage = SurfaceStage::new().child(plain_menu("menu-stage", key));
    let probe = WidthProbe::new(Room::Narrow).child(plain_menu("menu-narrow", key));
    DemoFrame::new("Menu", DONE)
        .child(states)
        .child(stage)
        .child(probe)
        .child(readout(cx, "gallery-overlays-readout-picked", &picked))
        .child(Note::new("gallery-overlays-note-menu"))
        .into_any_element()
}

fn popover(window: &mut Window, cx: &mut App) -> AnyElement {
    let group = window
        .use_keyed_state("popovers-group", cx, |_, _| Popovers::new())
        .read(cx)
        .clone();
    let mut row = StateRow::new();
    for (id, label, placement) in [
        ("pop-a", "gallery-overlays-pop-a", Placement::BottomStart),
        ("pop-b", "gallery-overlays-pop-b", Placement::BottomEnd),
        ("pop-c", "gallery-overlays-pop-c", Placement::TopStart),
        ("pop-d", "gallery-overlays-pop-d", Placement::End),
    ] {
        let toggle = group.clone();
        let dismiss = group.clone();
        row = row.state(
            label,
            Popover::new(id)
                .group(&group)
                .placement(placement)
                .on_dismiss(move |window, _| dismiss.close(window))
                .trigger(
                    Button::new((id, 1usize), Msg::key(label).resolve())
                        .on_click(move |_, window, _| toggle.toggle(id, window)),
                )
                .content(div().child(Msg::key("gallery-overlays-pop-body").resolve())),
        );
    }
    let open = group
        .current()
        .map(|id| SharedString::from(id.to_string()))
        .unwrap_or_else(|| Msg::key("gallery-overlays-none").resolve());
    DemoFrame::new("Popover", DONE)
        .child(row)
        .child(div().h(px(cx.theme().metrics.control_height_lg * 3.0)))
        .child(readout(cx, "gallery-overlays-readout-open", &open))
        .child(Note::new("gallery-overlays-note-popover"))
        .into_any_element()
}

fn popup(window: &mut Window, cx: &mut App) -> AnyElement {
    let key = &held(window, cx, "popup-picked");
    let picked = key.read(cx).clone();
    let theme = cx.theme();
    let area = |text: &'static str| {
        div()
            .p(px(theme.metrics.spacing_4))
            .border(px(theme.metrics.border_width))
            .border_color(theme.border)
            .rounded(px(theme.metrics.radius_md))
            .child(Msg::key(text).resolve())
    };
    let host = Popup::new("popup-demo")
        .target(area("gallery-overlays-popup-target"))
        .heading("gallery-overlays-menu-heading")
        .item(row("copy", "gallery-overlays-menu-copy", key))
        .item(row("paste", "gallery-overlays-menu-paste", key).disabled(true))
        .separator()
        .item(row("delete", "gallery-overlays-menu-delete", key).destructive(true));
    let short = Popup::new("popup-short")
        .target(area("gallery-overlays-popup-short"))
        .item(row("ok", "gallery-overlays-menu-ok", key));
    let leave = Popup::new("popup-leave")
        .target(area("gallery-overlays-popup-leave"))
        .close_on_leave(true)
        .item(row("copy", "gallery-overlays-menu-copy", key))
        .item(row("ok", "gallery-overlays-menu-ok", key));
    DemoFrame::new("Popup", DONE)
        .child(
            StateRow::new()
                .state("gallery-overlays-state-plain", host)
                .state("gallery-overlays-state-short", short)
                .state("gallery-overlays-state-leave", leave),
        )
        .child(readout(cx, "gallery-overlays-readout-picked", &picked))
        .child(Note::new("gallery-overlays-note-popup"))
        .into_any_element()
}

fn tooltip(_window: &mut Window, cx: &mut App) -> AnyElement {
    let states = StateRow::new()
        .state(
            "gallery-overlays-state-hover",
            Button::new(
                "tip-hover",
                Msg::key("gallery-overlays-tip-hover").resolve(),
            )
            .tipped("tip-1", "gallery-overlays-tip-text"),
        )
        .state(
            "gallery-overlays-state-open",
            Tooltip::with_id("tip-open", "gallery-overlays-tip-text")
                .open(true)
                .child(div().child(Msg::key("gallery-overlays-tip-trigger").resolve())),
        )
        .state(
            "gallery-overlays-state-long",
            Tooltip::with_id("tip-long", "gallery-overlays-tip-long")
                .open(true)
                .child(div().child(Msg::key("gallery-overlays-tip-trigger").resolve())),
        )
        .state(
            "gallery-overlays-state-short",
            Tooltip::with_id("tip-short", "gallery-overlays-tip-short")
                .open(true)
                .child(div().child(Msg::key("gallery-overlays-tip-trigger").resolve())),
        )
        .state(
            "gallery-overlays-state-disabled",
            Button::new(
                "tip-disabled",
                Msg::key("gallery-overlays-tip-hover").resolve(),
            )
            .disabled(true)
            .tipped("tip-2", "gallery-overlays-tip-disabled"),
        );
    let stage = SurfaceStage::new().child(
        Tooltip::with_id("tip-stage", "gallery-overlays-tip-text")
            .open(true)
            .child(div().child(Msg::key("gallery-overlays-tip-trigger").resolve())),
    );
    let _ = cx;
    DemoFrame::new("Tooltip", DONE)
        .child(states)
        .child(stage)
        .child(Note::new("gallery-overlays-note-tooltip"))
        .into_any_element()
}
