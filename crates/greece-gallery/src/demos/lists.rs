//! Demos of the Lists group (owner: agent 5).
//!
//! One demo per component, each with the states of section 14.8 of the plan.
//! The components take their text from `list.ftl`, which the shared i18n
//! file does not embed yet (REQUEST in the agent report), so `entries`
//! registers it once. Remove that call when the embed lands.

use greece::gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement, ScrollHandle,
    StatefulInteractiveElement as _, Styled, Window, div, px,
};
use greece::{
    Carousel, EdgeFade, FadeEdge, Lazy, Msg, Room, ScrollAnchor, ThemeContextExt as _, VirtualList,
    VirtualListState,
};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow, WidthProbe};

/// Rows in the virtual list demo.
const ROWS: usize = 100_000;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    // Temporary: see the module docs.
    let _ = greece::ui::i18n::register_ftl(
        "en-US",
        include_str!("../../../greece-ui/locales/en-US/list.ftl"),
    );
    let done = |name, demo| Entry {
        name,
        group: Group::Lists,
        status: Status::Done,
        agent: 5,
        demo,
    };
    vec![
        done("VirtualList", virtual_list),
        done("Lazy", lazy),
        done("ScrollAnchor", scroll_anchor),
        done("EdgeFade", edge_fade),
        done("Carousel", carousel),
    ]
}

/// A row: short for even indexes, long for every seventh, medium otherwise.
fn row_text(ix: usize) -> Msg {
    if ix % 7 == 6 {
        Msg::key("gallery-lists-row-long")
    } else if ix % 2 == 0 {
        Msg::key("gallery-lists-row-short")
    } else {
        Msg::literal(format!("Row {ix}"))
    }
}

fn virtual_list(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window
        .use_keyed_state("demo-virtual-state", cx, |_, cx| {
            VirtualListState::new(cx, ROWS).overscan(8)
        })
        .read(cx)
        .clone();
    let theme = cx.theme();
    let hover = theme.row_hover;
    let readout = Msg::key("gallery-lists-virtual-readout")
        .arg("count", ROWS as i64)
        .arg("first", state.first_visible() as i64);
    DemoFrame::new("VirtualList", Status::Done)
        .child(Note::new("gallery-lists-virtual-note"))
        .child(Note::new(readout))
        .child(div().h(px(240.0)).child(
            VirtualList::new("demo-virtual", &state, "gallery-lists-virtual-label").item(
                move |ix, _window, _cx| {
                    div()
                        .id(("demo-row", ix))
                        .px(px(8.0))
                        .py(px(4.0))
                        .hover(move |style| style.bg(hover))
                        .child(format!("{ix}  {}", row_text(ix).resolve()))
                },
            ),
        ))
        .into_any_element()
}

fn lazy(_window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let (border, radius) = (theme.border, px(theme.metrics.radius_md));
    DemoFrame::new("Lazy", Status::Done)
        .child(Note::new("gallery-lists-lazy-note"))
        .child(
            div()
                .id("demo-lazy-scroll")
                .h(px(240.0))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .children((0usize..40).map(move |ix| {
                    Lazy::new(("demo-lazy", ix as usize), move |_window, _cx| {
                        div()
                            .h(px(80.0))
                            .p(px(8.0))
                            .border_1()
                            .border_color(border)
                            .rounded(radius)
                            .child(format!(
                                "{} {ix}",
                                Msg::key("gallery-lists-lazy-built").resolve()
                            ))
                    })
                    .placeholder_height(px(80.0))
                })),
        )
        .into_any_element()
}

fn scroll_anchor(window: &mut Window, cx: &mut App) -> AnyElement {
    let above = window.use_keyed_state("demo-anchor-rows", cx, |_, _| 3usize);
    let handle = window
        .use_keyed_state("demo-anchor-handle", cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone();
    let count = *above.read(cx);
    let theme = cx.theme();
    let accent = theme.accent;
    let border = theme.border;
    let add = div()
        .id("demo-anchor-add")
        .cursor_pointer()
        .px(px(8.0))
        .py(px(4.0))
        .border_1()
        .border_color(border)
        .child(Msg::key("gallery-lists-anchor-add").resolve())
        .on_click(move |_, _window, cx| {
            above.update(cx, |rows, cx| {
                *rows += 2;
                cx.notify();
            })
        });
    DemoFrame::new("ScrollAnchor", Status::Done)
        .child(Note::new("gallery-lists-anchor-note"))
        .child(add)
        .child(
            div()
                .id("demo-anchor-scroll")
                .h(px(160.0))
                .overflow_y_scroll()
                .track_scroll(&handle)
                .children((0..count).map(|ix| div().h(px(28.0)).child(format!("Row {ix}"))))
                .child(
                    ScrollAnchor::new("demo-anchor", &handle).child(
                        div()
                            .h(px(28.0))
                            .text_color(accent)
                            .child(Msg::key("gallery-lists-anchor-marked").resolve()),
                    ),
                )
                .children((0..30).map(|ix| div().h(px(28.0)).child(format!("After {ix}")))),
        )
        .into_any_element()
}

fn edge_fade(window: &mut Window, cx: &mut App) -> AnyElement {
    let handle = window
        .use_keyed_state("demo-fade-handle", cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone();
    DemoFrame::new("EdgeFade", Status::Done)
        .child(Note::new("gallery-lists-fade-note"))
        .child(
            div()
                .relative()
                .h(px(160.0))
                .child(
                    div()
                        .id("demo-fade-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&handle)
                        .children((0..30).map(|ix| div().h(px(28.0)).child(format!("Row {ix}")))),
                )
                .child(EdgeFade::new(FadeEdge::Top).scroll(&handle))
                .child(EdgeFade::new(FadeEdge::Bottom).scroll(&handle)),
        )
        .into_any_element()
}

fn cards(count: usize, long_at: Option<usize>) -> impl Iterator<Item = AnyElement> {
    (0..count).map(move |ix| {
        let text = if Some(ix) == long_at {
            Msg::key("gallery-lists-carousel-long")
        } else {
            Msg::literal(format!("Card {ix}"))
        };
        div()
            .flex_none()
            .w(px(120.0))
            .h(px(80.0))
            .p(px(8.0))
            .border_1()
            .child(text.resolve())
            .into_any_element()
    })
}

fn carousel(_window: &mut Window, _cx: &mut App) -> AnyElement {
    DemoFrame::new("Carousel", Status::Done)
        .child(Note::new("gallery-lists-carousel-note"))
        .child(
            StateRow::new()
                .state(
                    "gallery-lists-carousel-fits",
                    div().w(px(420.0)).child(
                        Carousel::new("demo-carousel-fits")
                            .label(Msg::literal("Fits"))
                            .children(cards(2, None)),
                    ),
                )
                .state(
                    "gallery-lists-carousel-overflows",
                    div().w(px(420.0)).child(
                        Carousel::new("demo-carousel-overflows")
                            .label(Msg::literal("Overflows"))
                            .children(cards(12, Some(3))),
                    ),
                ),
        )
        .child(
            WidthProbe::new(Room::Narrow).child(
                Carousel::new("demo-carousel-narrow")
                    .label(Msg::literal("Narrow"))
                    .children(cards(12, Some(1))),
            ),
        )
        .into_any_element()
}
