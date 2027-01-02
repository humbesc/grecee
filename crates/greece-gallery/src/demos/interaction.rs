//! Demos of the Interaction group (owner: agent 18).
//!
//! One demo per component with the states of plan 14.8: a live case that the
//! caller holds, a refused or disabled case, a long and a short label, a
//! narrow and a wide stage, and a note naming the keys or gestures that work.

use crate::state::keyed_state;
use greece::gpui::{
    AnyElement, App, Entity, IntoElement, ParentElement, SharedString, Styled, Window, div, px,
};
use greece::{
    Draggable, DropPlace, DropTarget, LongPress, MenuItem, Msg, Swipe, SwipeDirection,
    ThemeContextExt as _,
};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow};

const DONE: Status = Status::Done;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    let entry = |name, demo| Entry {
        name,
        group: Group::Interaction,
        status: DONE,
        agent: 18,
        demo,
    };
    vec![
        entry("DragAndDrop", drag_and_drop),
        entry("LongPress", long_press),
        entry("Swipe", swipe),
    ]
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

fn set<T: 'static>(state: &Entity<T>, cx: &mut App, value: T) {
    state.update(cx, |v, cx| {
        *v = value;
        cx.notify();
    });
}

/// A plain block with text, the content of every demo.
fn chip(cx: &App, width: f32, text: impl Into<SharedString>) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .w(px(width))
        .px(px(theme.metrics.spacing_3))
        .py(px(theme.metrics.spacing_2))
        .rounded(px(theme.metrics.radius_md))
        .bg(theme.control)
        .text_size(px(theme.metrics.font_size_md))
        .text_color(theme.text_primary)
        .child(text.into())
}

fn readout(cx: &App, msg: Msg) -> AnyElement {
    let theme = cx.theme();
    div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(msg.resolve())
        .into_any_element()
}

fn place_name(place: DropPlace) -> &'static str {
    match place {
        DropPlace::Above => "above",
        DropPlace::Below => "below",
        DropPlace::Into => "into",
    }
}

/// `order` with `from` moved next to `to` at `place` (`Into` counts as below).
fn moved(order: &[usize], from: usize, to: usize, place: DropPlace) -> Vec<usize> {
    let mut next: Vec<usize> = order.iter().copied().filter(|&i| i != from).collect();
    let at = next.iter().position(|&i| i == to).unwrap_or(next.len());
    next.insert(
        if place == DropPlace::Above {
            at
        } else {
            at + 1
        },
        from,
    );
    next
}

fn drag_and_drop(window: &mut Window, cx: &mut App) -> AnyElement {
    let (order_state, order) = held(window, cx, "dd-order", vec![0usize, 1, 2, 3]);
    let (last, last_drop) = held(window, cx, "dd-last", String::from("none"));
    let (folder, in_folder) = held(window, cx, "dd-folder", 0usize);
    let names = [
        "Apples",
        "Bananas",
        "Cherries",
        "A very long name that does not fit",
    ];

    let mut list = div().flex().flex_col().w(px(260.0)).gap(px(4.0));
    for (pos, &item) in order.iter().enumerate() {
        let (os, ls) = (order_state.clone(), last.clone());
        let (nudge_os, snapshot) = (order_state.clone(), order.clone());
        list = list.child(
            DropTarget::<usize>::new(("dd-slot", item))
                .on_drop({
                    let order = order.clone();
                    move |&from, place, _, cx| {
                        if from != item {
                            set(&os, cx, moved(&order, from, item, place));
                            set(&ls, cx, format!("{} {}", names[from], place_name(place)));
                        }
                    }
                })
                .child(
                    Draggable::new(("dd-item", item), item)
                        .label(Msg::literal(names[item]))
                        .grip(true)
                        .on_nudge(move |by, _, cx| {
                            let to = (pos as i32 + by).clamp(0, snapshot.len() as i32 - 1) as usize;
                            let mut next = snapshot.clone();
                            next.swap(pos, to);
                            set(&nudge_os, cx, next);
                        })
                        .child(chip(cx, 220.0, names[item])),
                ),
        );
    }

    let f = folder.clone();
    let folder_demo = DropTarget::<usize>::new("dd-folder-target")
        .allow_into(true)
        .on_drop(move |_, place, _, cx| {
            if place == DropPlace::Into {
                set(&f, cx, in_folder + 1);
            }
        })
        .child(chip(cx, 180.0, "Folder: drop inside"));

    let refused = DropTarget::<usize>::new("dd-refuse")
        .accepts(|&n| n % 2 == 0)
        .on_drop(|_, _, _, _| {})
        .child(chip(cx, 180.0, "Accepts even items only"));

    let states = StateRow::new()
        .state(
            "gallery-interaction-state-reorder",
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(list)
                .child(readout(
                    cx,
                    Msg::key("gallery-interaction-readout-drop").arg("last", last_drop),
                )),
        )
        .state(
            "gallery-interaction-state-into",
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(folder_demo)
                .child(readout(
                    cx,
                    Msg::key("gallery-interaction-readout-folder").arg("count", in_folder as i64),
                )),
        )
        .state("gallery-interaction-state-refused", refused)
        .state(
            "gallery-interaction-state-disabled",
            Draggable::new("dd-off", 9usize)
                .label(Msg::literal("Locked"))
                .disabled(true)
                .grip(true)
                .child(chip(cx, 180.0, "Cannot be lifted")),
        )
        .state(
            "gallery-interaction-state-narrow",
            Draggable::new("dd-narrow", 8usize)
                .label(Msg::literal("Narrow"))
                .child(chip(cx, 96.0, "Narrow")),
        );
    DemoFrame::new("DragAndDrop", DONE)
        .child(states)
        .child(Note::new("gallery-interaction-note-drag"))
        .into_any_element()
}

fn long_press(window: &mut Window, cx: &mut App) -> AnyElement {
    let (fired, count) = held(window, cx, "lp-count", 0usize);
    let (over, pointer) = held(window, cx, "lp-pointer", String::from("not held"));
    let (picked_state, picked) = held(window, cx, "lp-picked", String::from("nothing"));

    let c = fired.clone();
    let plain = LongPress::new("lp-plain")
        .on_long_press(move |_, _, cx| set(&c, cx, count + 1))
        .child(chip(cx, 200.0, "Hold me"));

    let (o1, o2) = (over.clone(), over.clone());
    let menu_item = |id: &'static str, label: &'static str, ps: &Entity<String>| {
        let ps = ps.clone();
        MenuItem::new(id, Msg::literal(label))
            .on_select(move |_, cx| set(&ps, cx, label.to_string()))
    };
    let with_menu = LongPress::new("lp-menu")
        .menu_label(Msg::literal("Card actions"))
        .item(menu_item("lp-share", "Share", &picked_state))
        .item(menu_item("lp-rename", "Rename", &picked_state))
        .separator()
        .item(
            MenuItem::new("lp-delete", Msg::literal("Delete"))
                .destructive(true)
                .on_select({
                    let ps = picked_state.clone();
                    move |_, cx| set(&ps, cx, "Delete".to_string())
                }),
        )
        .on_drag(move |at, _, cx| {
            set(
                &o1,
                cx,
                format!("{:.0}, {:.0}", f32::from(at.x), f32::from(at.y)),
            )
        })
        .on_release(move |_, _, cx| set(&o2, cx, "released".to_string()))
        .child(chip(cx, 200.0, "Hold to open the menu"));

    let states = StateRow::new()
        .state(
            "gallery-interaction-state-press",
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(plain)
                .child(readout(
                    cx,
                    Msg::key("gallery-interaction-readout-presses").arg("count", count as i64),
                )),
        )
        .state(
            "gallery-interaction-state-press-menu",
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(with_menu)
                .child(readout(
                    cx,
                    Msg::key("gallery-interaction-readout-pointer").arg("at", pointer),
                ))
                .child(readout(
                    cx,
                    Msg::key("gallery-interaction-readout-picked").arg("row", picked),
                )),
        )
        .state(
            "gallery-interaction-state-narrow",
            LongPress::new("lp-narrow").child(chip(cx, 80.0, "Hold")),
        )
        .state(
            "gallery-interaction-state-long-label",
            LongPress::new("lp-long").child(chip(
                cx,
                320.0,
                "A much longer label that a long press can still hold",
            )),
        );
    DemoFrame::new("LongPress", DONE)
        .child(states)
        .child(Note::new("gallery-interaction-note-press"))
        .into_any_element()
}

fn swipe(window: &mut Window, cx: &mut App) -> AnyElement {
    let (page_state, page) = held(window, cx, "sw-page", 0usize);
    let (log, last) = held(window, cx, "sw-last", String::from("none"));
    let pages = 4usize;

    let area = |id: &'static str, width: f32| {
        let (ps, ls) = (page_state.clone(), log.clone());
        Swipe::new(id)
            .on_swipe(move |dir, _, cx| {
                let next = match dir {
                    SwipeDirection::Right => page.saturating_sub(1),
                    SwipeDirection::Left => (page + 1).min(pages - 1),
                };
                set(&ps, cx, next);
                set(&ls, cx, format!("{dir:?}"));
            })
            .child(chip(cx, width, format!("Page {} of {pages}", page + 1)))
    };
    let states = StateRow::new()
        .state(
            "gallery-interaction-state-swipe",
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(area("sw-live", 240.0))
                .child(readout(
                    cx,
                    Msg::key("gallery-interaction-readout-swipe").arg("dir", last),
                )),
        )
        .state("gallery-interaction-state-narrow", area("sw-narrow", 96.0))
        .state("gallery-interaction-state-wide", area("sw-wide", 480.0));
    DemoFrame::new("Swipe", DONE)
        .child(states)
        .child(Note::new("gallery-interaction-note-swipe"))
        .into_any_element()
}
