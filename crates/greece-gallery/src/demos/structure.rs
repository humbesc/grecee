//! Demos of the Structure group (owner: agent 14).
//!
//! One demo per component with the states of plan 14.8: every state, a long
//! and a short text, a width probe for the components that adapt to width, a
//! live readout of the value the caller holds, and a note naming the keys.
//! The cards and panels are opaque, so there is no surface stage.

use crate::state::keyed_state;
use greece::blocks::{Control as _, Pressable as _};
use greece::gpui::{AnyElement, App, Entity, IntoElement, ParentElement, Styled, Window, div, px};
use greece::{
    Card, Container, Fact, InfoCard, Msg, NavBar, NavBarItem, PageDots, PanelSide, Room, Separator,
    SidePanel, Tab, TabBar, TabStyle, Tabs, ThemeContextExt as _,
};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow, WidthProbe};

const DONE: Status = Status::Done;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    let entry = |name, demo| Entry {
        name,
        group: Group::Structure,
        status: DONE,
        agent: 14,
        demo,
    };
    vec![
        entry("Card", card),
        entry("Panel", panel),
        entry("Separator", separator),
        entry("Tabs", tabs),
        entry("PageDots", page_dots),
        entry("InfoCard", info_card),
        entry("NavBar", nav_bar),
        entry("Container", container),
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

/// A line of text that shows the value the caller holds.
fn readout(cx: &App, key: &'static str, value: String) -> AnyElement {
    let theme = cx.theme();
    div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(Msg::key(key).arg("value", value).resolve())
        .into_any_element()
}

/// A block of fixed size standing in for media.
fn media(cx: &App, height: f32) -> impl IntoElement {
    let theme = cx.theme();
    div().w_full().h(px(height)).bg(theme.accent)
}

fn card(window: &mut Window, cx: &mut App) -> AnyElement {
    let (clicks, count) = held(window, cx, "card-clicks", 0_u32);
    let (chosen, is_chosen) = held(window, cx, "card-chosen", false);
    let states = StateRow::new()
        .state(
            "gallery-structure-state-default",
            div().w(px(240.0)).child(
                Card::new("card-plain")
                    .eyebrow("gallery-structure-eyebrow")
                    .title("gallery-structure-title")
                    .description("gallery-structure-description"),
            ),
        )
        .state(
            "gallery-structure-state-media",
            div().w(px(240.0)).child(
                Card::new("card-media")
                    .media(media(cx, 96.0))
                    .title("gallery-structure-title")
                    .description("gallery-structure-description")
                    .action("gallery-structure-action"),
            ),
        )
        .state(
            "gallery-structure-state-hover-action",
            div().w(px(240.0)).child(
                Card::new("card-hover")
                    .title("gallery-structure-title")
                    .collapsed_action("gallery-structure-action")
                    .on_click(|_, _, _| {}),
            ),
        )
        .state(
            "gallery-structure-state-selected",
            div().w(px(240.0)).child(
                Card::new("card-selected")
                    .title("gallery-structure-title")
                    .selected(true),
            ),
        )
        .state(
            "gallery-structure-state-skeleton",
            div()
                .w(px(240.0))
                .child(Card::new("card-skeleton").skeleton(true)),
        )
        .state(
            "gallery-structure-state-tile",
            Card::new("card-tile")
                .tile(px(140.0))
                .media(media(cx, 80.0))
                .title("gallery-structure-title-short")
                .on_click(|_, _, _| {}),
        )
        .state(
            "gallery-structure-state-circle",
            Card::new("card-circle")
                .tile(px(110.0))
                .circle()
                .title("gallery-structure-title-short")
                .on_click(|_, _, _| {}),
        )
        .state(
            "gallery-structure-state-long",
            div().w(px(240.0)).child(
                Card::new("card-long")
                    .title("gallery-structure-title-long")
                    .description("gallery-structure-description-long"),
            ),
        )
        .state(
            "gallery-structure-state-short",
            div()
                .w(px(120.0))
                .child(Card::new("card-short").title("gallery-structure-title-short")),
        )
        .state(
            "gallery-structure-state-live",
            div()
                .flex()
                .flex_col()
                .w(px(240.0))
                .child(
                    Card::new("card-live")
                        .title("gallery-structure-title")
                        .selected(is_chosen)
                        .on_click({
                            let (clicks, chosen) = (clicks.clone(), chosen.clone());
                            move |_, _, cx| {
                                set(&clicks, cx, count + 1);
                                set(&chosen, cx, !is_chosen);
                            }
                        }),
                )
                .child(readout(
                    cx,
                    "gallery-structure-readout-clicks",
                    count.to_string(),
                )),
        );
    DemoFrame::new("Card", DONE)
        .child(states)
        .child(Note::new("gallery-structure-note-card"))
        .into_any_element()
}

fn panel(window: &mut Window, cx: &mut App) -> AnyElement {
    let (left, left_width) = held(window, cx, "panel-left", 220.0_f32);
    let (right, right_width) = held(window, cx, "panel-right", 220.0_f32);
    let stage = |panel: SidePanel, right_side: bool| {
        let row = div().flex().h(px(200.0)).border_1();
        if right_side {
            row.flex_row_reverse().child(panel)
        } else {
            row.child(panel)
        }
    };
    let states = StateRow::new()
        .state(
            "gallery-structure-state-left",
            stage(
                SidePanel::new("panel-left", px(left_width))
                    .min(px(120.0))
                    .max(px(360.0))
                    .on_resize(move |w, _, cx| set(&left, cx, w.as_f32()))
                    .child("gallery-structure-title"),
                false,
            ),
        )
        .state(
            "gallery-structure-state-right",
            stage(
                SidePanel::new("panel-right", px(right_width))
                    .side(PanelSide::Right)
                    .min(px(120.0))
                    .max(px(360.0))
                    .clear_scrollbar(true)
                    .on_resize(move |w, _, cx| set(&right, cx, w.as_f32()))
                    .child("gallery-structure-title"),
                true,
            ),
        )
        .state(
            "gallery-structure-state-fixed",
            stage(
                SidePanel::new("panel-fixed", px(160.0)).child("gallery-structure-title-short"),
                false,
            ),
        )
        .state(
            "gallery-structure-state-live",
            readout(
                cx,
                "gallery-structure-readout-width",
                format!("{left_width:.0} / {right_width:.0}"),
            ),
        );
    DemoFrame::new("Panel", DONE)
        .child(states)
        .child(Note::new("gallery-structure-note-panel"))
        .into_any_element()
}

fn separator(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let states = StateRow::new()
        .state(
            "gallery-structure-state-horizontal",
            div()
                .w(px(200.0))
                .child(Separator::new().id("sep-h").length(px(200.0))),
        )
        .state(
            "gallery-structure-state-vertical",
            div().h(px(60.0)).child(
                Separator::new()
                    .id("sep-v")
                    .orientation(greece::gpui::Orientation::Vertical)
                    .length(px(60.0)),
            ),
        )
        .state(
            "gallery-structure-state-short",
            Separator::new().id("sep-short").length(px(24.0)),
        );
    DemoFrame::new("Separator", DONE)
        .child(states)
        .child(Note::new("gallery-structure-note-separator"))
        .into_any_element()
}

fn tab_list(bar: TabBar) -> TabBar {
    bar.tab(Tab::new("one", "gallery-structure-tab-one"))
        .tab(Tab::new("two", "gallery-structure-tab-two"))
        .tab(Tab::new("three", "gallery-structure-tab-three").disabled(true))
        .tab(Tab::new("four", "gallery-structure-tab-four"))
        .tab(Tab::new("five", "gallery-structure-tab-five"))
        .tab(Tab::new("six", "gallery-structure-tab-long"))
}

fn tabs(window: &mut Window, cx: &mut App) -> AnyElement {
    let (seg, seg_at) = held(window, cx, "tabs-seg", 0_usize);
    let (line, line_at) = held(window, cx, "tabs-line", 1_usize);
    let (narrow, narrow_at) = held(window, cx, "tabs-narrow", 0_usize);
    let states = StateRow::new()
        .state(
            "gallery-structure-state-segmented",
            tab_list(TabBar::new("tabs-seg").selected(seg_at).on_change({
                let seg = seg.clone();
                move |i, _, cx| set(&seg, cx, i)
            })),
        )
        .state(
            "gallery-structure-state-underline",
            tab_list(
                TabBar::new("tabs-line")
                    .tab_style(TabStyle::Underline)
                    .selected(line_at)
                    .on_change({
                        let line = line.clone();
                        move |i, _, cx| set(&line, cx, i)
                    }),
            ),
        )
        .state(
            "gallery-structure-state-panel",
            Tabs::new("tabs-panel")
                .tab(Tab::new("a", "gallery-structure-tab-one"))
                .tab(Tab::new("b", "gallery-structure-tab-two"))
                .selected(seg_at.min(1))
                .on_change({
                    let seg = seg.clone();
                    move |i, _, cx| set(&seg, cx, i)
                })
                .content(|_, _, _| "gallery-structure-description".into_any_element()),
        )
        .state(
            "gallery-structure-state-live",
            readout(
                cx,
                "gallery-structure-readout-index",
                format!("{seg_at} / {line_at}"),
            ),
        );
    let probes =
        Room::ALL
            .into_iter()
            .take(3)
            .fold(div().flex().flex_col().gap(px(8.0)), |column, room| {
                let (narrow, at) = (narrow.clone(), narrow_at);
                column.child(
                    WidthProbe::new(room).child(
                        tab_list(TabBar::new(("tabs-probe", room as usize)).max_visible(
                            match room {
                                Room::Tiny => 2,
                                Room::Narrow => 3,
                                _ => 6,
                            },
                        ))
                        .selected(at)
                        .on_change(move |i, _, cx| set(&narrow, cx, i)),
                    ),
                )
            });
    DemoFrame::new("Tabs", DONE)
        .child(states)
        .child(probes)
        .child(Note::new("gallery-structure-note-tabs"))
        .into_any_element()
}

fn page_dots(window: &mut Window, cx: &mut App) -> AnyElement {
    let (page, at) = held(window, cx, "dots-page", 0_usize);
    let dots = |id: &'static str, count: usize, current: usize| {
        let page = page.clone();
        PageDots::new(id, count, current).on_select(move |p, _, cx| set(&page, cx, p))
    };
    let states = StateRow::new()
        .state(
            "gallery-structure-state-short",
            dots("dots-3", 3, at.min(2)),
        )
        .state(
            "gallery-structure-state-default",
            dots("dots-7", 7, at.min(6)),
        )
        .state(
            "gallery-structure-state-long",
            dots("dots-40", 40, at.min(39)),
        )
        .state(
            "gallery-structure-state-single",
            PageDots::new("dots-1", 1, 0),
        )
        .state(
            "gallery-structure-state-live",
            readout(cx, "gallery-structure-readout-index", at.to_string()),
        );
    DemoFrame::new("PageDots", DONE)
        .child(states)
        .child(Note::new("gallery-structure-note-dots"))
        .into_any_element()
}

fn info_card(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let states = StateRow::new()
        .state(
            "gallery-structure-state-default",
            div().w(px(260.0)).child(
                InfoCard::new("info-plain")
                    .title("gallery-structure-title")
                    .fact(Fact::new(
                        "gallery-structure-fact-length",
                        Msg::literal("3:42"),
                    ))
                    .fact(Fact::new(
                        "gallery-structure-fact-size",
                        Msg::literal("8.4 MB"),
                    )),
            ),
        )
        .state(
            "gallery-structure-state-long",
            div()
                .w(px(260.0))
                .child(InfoCard::new("info-long").fact(Fact::new(
                    "gallery-structure-fact-length",
                    Msg::key("gallery-structure-description-long"),
                ))),
        )
        .state(
            "gallery-structure-state-empty",
            div()
                .w(px(260.0))
                .child(InfoCard::new("info-empty").title("gallery-structure-title")),
        );
    DemoFrame::new("InfoCard", DONE)
        .child(states)
        .child(Note::new("gallery-structure-note-info"))
        .into_any_element()
}

fn nav_items() -> Vec<NavBarItem> {
    vec![
        NavBarItem::new(0, "gallery-structure-nav-home", "").group("gallery-structure-nav-main"),
        NavBarItem::new(1, "gallery-structure-nav-library", "").group("gallery-structure-nav-main"),
        NavBarItem::new(2, "gallery-structure-nav-long", "").group("gallery-structure-nav-other"),
    ]
}

fn nav_bar(window: &mut Window, cx: &mut App) -> AnyElement {
    let (active, at) = held(window, cx, "nav-active", 0_usize);
    let bar = |collapsed: bool, id_active: Option<usize>| {
        let active = active.clone();
        div()
            .h(px(220.0))
            .w(px(if collapsed { 64.0 } else { 220.0 }))
            .child(
                NavBar::new(nav_items())
                    .collapsed(collapsed)
                    .active(id_active)
                    .on_activate(move |id, _, cx| set(&active, cx, id)),
            )
    };
    let (folded, folded_now) = held(window, cx, "nav-folded", Vec::<usize>::new());
    let foldable = {
        let folded = folded.clone();
        let now = folded_now.clone();
        div().h(px(220.0)).w(px(220.0)).child(
            NavBar::new(nav_items())
                .collapsible_groups(true)
                .folded_groups(folded_now.clone())
                .on_group_toggle(move |index, expanded, _, cx| {
                    let mut next: Vec<usize> =
                        now.iter().copied().filter(|i| *i != index).collect();
                    if !expanded {
                        next.push(index);
                    }
                    set(&folded, cx, next);
                }),
        )
    };
    let states = StateRow::new()
        .state("gallery-structure-state-expanded", bar(false, Some(at)))
        .state("gallery-structure-state-groups", foldable)
        .state("gallery-structure-state-collapsed", bar(true, Some(at)))
        .state("gallery-structure-state-none", bar(false, None))
        .state(
            "gallery-structure-state-live",
            readout(cx, "gallery-structure-readout-index", at.to_string()),
        );
    DemoFrame::new("NavBar", DONE)
        .child(states)
        .child(Note::new("gallery-structure-note-nav"))
        .into_any_element()
}

fn container(_window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let (spacing, border) = (theme.metrics.spacing_2, theme.border);
    let chip = move |key: &'static str| {
        div()
            .p(px(spacing))
            .border_1()
            .border_color(border)
            .child(Msg::key(key).resolve())
    };
    let states = StateRow::new()
        .state(
            "gallery-structure-state-row",
            Container::row()
                .gap(px(spacing))
                .child(chip("gallery-structure-title-short"))
                .child(chip("gallery-structure-title")),
        )
        .state(
            "gallery-structure-state-column",
            Container::column()
                .gap(px(spacing))
                .child(chip("gallery-structure-title-short"))
                .child(chip("gallery-structure-title")),
        );
    DemoFrame::new("Container", DONE)
        .child(states)
        .child(Note::new("gallery-structure-note-container"))
        .into_any_element()
}
