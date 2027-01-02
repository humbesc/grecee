//! Demos of the Scroll group (owner: agent 4).
//!
//! One demo per component, each with the states of plan 14.8: long and short
//! content, every scrollbar mode, a live offset readout, and a note naming the
//! keys that work.

use crate::state::keyed_state;
use greece::gpui::{
    AnyElement, App, Axis, InteractiveElement, IntoElement, ParentElement, ScrollHandle,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use greece::{
    Button, Msg, ScrollArea, ScrollToTop, Scrollbar, ScrollbarMode, SmoothScroll,
    ThemeContextExt as _, WheelNotch,
};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow};

const DONE: Status = Status::Done;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    let entry = |name, demo| Entry {
        name,
        group: Group::Scroll,
        status: DONE,
        agent: 4,
        demo,
    };
    vec![
        entry("ScrollArea", scroll_area),
        entry("Scrollbar", scrollbar),
        entry("SmoothScroll", smooth_scroll),
        entry("WheelNotch", wheel_notch),
        entry("ScrollToTop", scroll_to_top),
    ]
}

/// A stable handle kept across frames for one demo.
fn handle(window: &mut Window, cx: &mut App, key: &'static str) -> ScrollHandle {
    keyed_state(window, key, cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone()
}

/// `count` text rows. `wide` makes each row long enough to need a horizontal bar.
fn rows(count: usize, wide: bool) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .children((1..=count).map(|n| {
            let row = div()
                .flex_none()
                .child(Msg::key("gallery-scroll-row").arg("n", n as i64).resolve());
            if wide { row.w(px(520.0)) } else { row }
        }))
        .into_any_element()
}

/// The live offset of a handle, for the controlled-state readout.
fn readout(handle: &ScrollHandle, cx: &App) -> AnyElement {
    let offset = handle.offset();
    let theme = cx.theme();
    div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(
            Msg::key("gallery-scroll-readout")
                .arg("x", f64::from(-offset.x.as_f32()).round())
                .arg("y", f64::from(-offset.y.as_f32()).round())
                .resolve(),
        )
        .into_any_element()
}

/// A bordered box of fixed size around a scroll demo.
fn boxed(cx: &App, child: impl IntoElement) -> AnyElement {
    let theme = cx.theme();
    div()
        .w(px(220.0))
        .h(px(140.0))
        .border(px(theme.metrics.border_width))
        .border_color(theme.border)
        .rounded(px(theme.metrics.radius_md))
        .overflow_hidden()
        .child(child)
        .into_any_element()
}

fn scroll_area(window: &mut Window, cx: &mut App) -> AnyElement {
    let h1 = handle(window, cx, "scroll-area-live");
    let states = StateRow::new()
        .state(
            "gallery-scroll-state-vertical",
            boxed(
                cx,
                ScrollArea::new("sa-v").size_full().child(rows(30, false)),
            ),
        )
        .state(
            "gallery-scroll-state-horizontal",
            boxed(
                cx,
                ScrollArea::new("sa-h")
                    .horizontal()
                    .size_full()
                    .child(rows(4, true)),
            ),
        )
        .state(
            "gallery-scroll-state-both",
            boxed(
                cx,
                ScrollArea::new("sa-b")
                    .both()
                    .size_full()
                    .child(rows(30, true)),
            ),
        )
        .state(
            "gallery-scroll-state-padded",
            boxed(
                cx,
                ScrollArea::new("sa-p")
                    .padding_for_bar(true)
                    .scrollbar(ScrollbarMode::Always)
                    .size_full()
                    .child(rows(30, false)),
            ),
        )
        .state(
            "gallery-scroll-state-short",
            boxed(
                cx,
                ScrollArea::new("sa-s").size_full().child(rows(2, false)),
            ),
        )
        .state(
            "gallery-scroll-state-live",
            div()
                .flex()
                .flex_col()
                .child(boxed(
                    cx,
                    ScrollArea::new("sa-live")
                        .handle(&h1)
                        .size_full()
                        .child(rows(30, false)),
                ))
                .child(readout(&h1, cx)),
        );
    DemoFrame::new("ScrollArea", DONE)
        .child(states)
        .child(Note::new("gallery-scroll-note-keys"))
        .into_any_element()
}

fn scrollbar(window: &mut Window, cx: &mut App) -> AnyElement {
    let mut row = StateRow::new();
    for (key, label, mode) in [
        ("sb-auto", "gallery-scroll-mode-auto", ScrollbarMode::Auto),
        (
            "sb-always",
            "gallery-scroll-mode-always",
            ScrollbarMode::Always,
        ),
        (
            "sb-passive",
            "gallery-scroll-mode-passive",
            ScrollbarMode::Passive,
        ),
    ] {
        let h = handle(window, cx, key);
        row = row.state(
            label,
            div()
                .flex()
                .flex_col()
                .child(boxed(
                    cx,
                    div()
                        .relative()
                        .size_full()
                        .child(
                            div()
                                .id((key, 1usize))
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(&h)
                                .child(rows(30, false)),
                        )
                        .child(Scrollbar::new((key, 2usize), &h).mode(mode)),
                ))
                .child(readout(&h, cx)),
        );
    }
    let hz = handle(window, cx, "sb-horizontal");
    row = row.state(
        "gallery-scroll-mode-horizontal",
        boxed(
            cx,
            div()
                .relative()
                .size_full()
                .child(
                    div()
                        .id(("sb-horizontal", 1usize))
                        .size_full()
                        .overflow_x_scroll()
                        .track_scroll(&hz)
                        .child(rows(4, true)),
                )
                .child(
                    Scrollbar::new(("sb-horizontal", 2usize), &hz)
                        .axis(Axis::Horizontal)
                        .mode(ScrollbarMode::Always),
                ),
        ),
    );
    DemoFrame::new("Scrollbar", DONE)
        .child(row)
        .child(Note::new("gallery-scroll-note-bar"))
        .into_any_element()
}

fn smooth_scroll(window: &mut Window, cx: &mut App) -> AnyElement {
    let h = handle(window, cx, "smooth-handle");
    let smooth = keyed_state(window, "smooth-glide", cx, |_, _| SmoothScroll::new(&h))
        .read(cx)
        .clone();
    let (to_end, to_top, page) = (smooth.clone(), smooth.clone(), smooth.clone());
    let end_y = px(10_000.0);
    let controls = div()
        .flex()
        .flex_row()
        .gap(px(cx.theme().metrics.spacing_2))
        .child(
            Button::new("smooth-top", Msg::key("gallery-scroll-go-top").resolve())
                .on_click(move |_, _, _| to_top.scroll_to(px(0.0), px(0.0))),
        )
        .child(
            Button::new("smooth-page", Msg::key("gallery-scroll-go-page").resolve())
                .on_click(move |_, _, _| page.page(1)),
        )
        .child(
            Button::new("smooth-end", Msg::key("gallery-scroll-go-end").resolve())
                .on_click(move |_, _, _| to_end.scroll_to(px(0.0), end_y)),
        );
    DemoFrame::new("SmoothScroll", DONE)
        .child(controls)
        .child(boxed(
            cx,
            ScrollArea::new("smooth-area")
                .handle(&h)
                .smooth(&smooth)
                .size_full()
                .child(rows(60, false)),
        ))
        .child(readout(&h, cx))
        .child(Note::new("gallery-scroll-note-smooth"))
        .into_any_element()
}

fn wheel_notch(_window: &mut Window, cx: &mut App) -> AnyElement {
    let states = StateRow::new()
        .state(
            "gallery-scroll-notch-1",
            boxed(
                cx,
                ScrollArea::new("wn-1")
                    .wheel_notch(WheelNotch::lines(1.0))
                    .size_full()
                    .child(rows(60, false)),
            ),
        )
        .state(
            "gallery-scroll-notch-3",
            boxed(
                cx,
                ScrollArea::new("wn-3")
                    .wheel_notch(WheelNotch::default())
                    .size_full()
                    .child(rows(60, false)),
            ),
        )
        .state(
            "gallery-scroll-notch-8",
            boxed(
                cx,
                ScrollArea::new("wn-8")
                    .wheel_notch(WheelNotch::lines(8.0))
                    .size_full()
                    .child(rows(60, false)),
            ),
        );
    DemoFrame::new("WheelNotch", DONE)
        .child(states)
        .child(Note::new("gallery-scroll-note-notch"))
        .into_any_element()
}

fn scroll_to_top(window: &mut Window, cx: &mut App) -> AnyElement {
    let h = handle(window, cx, "top-handle");
    let area = div()
        .relative()
        .size_full()
        .child(
            ScrollArea::new("top-area")
                .handle(&h)
                .size_full()
                .child(rows(60, false)),
        )
        .child(
            div()
                .absolute()
                .bottom(px(cx.theme().metrics.spacing_2))
                .right(px(cx.theme().metrics.spacing_4))
                .child(ScrollToTop::new("top-button", &h).after_rows(2.0)),
        );
    DemoFrame::new("ScrollToTop", DONE)
        .child(boxed(cx, area))
        .child(readout(&h, cx))
        .child(Note::new("gallery-scroll-note-top"))
        .into_any_element()
}
