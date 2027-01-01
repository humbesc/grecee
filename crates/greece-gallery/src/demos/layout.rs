//! Demos of the Layout group (owner: agent 2).
//!
//! Responsibility: show the six-step width ladder, its helpers, the
//! breakpoints and `Steady`, using only types from `greece::layout`.

use greece::gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use greece::{AppWidth, Breakpoints, Msg, Room, Steady, ThemeContextExt as _};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{Note, StateRow, WidthProbe, room_min_width};

/// Widths, in logical pixels, fed to the `Steady` demo.
const STEADY_INPUTS: [f32; 6] = [100.0, 100.3, 100.5, 99.9, 101.2, 101.4];

/// Catalogue row with a finished demo.
fn done(name: &'static str, demo: crate::catalog::DemoFn) -> Entry {
    Entry {
        name,
        group: Group::Layout,
        status: Status::Done,
        agent: 2,
        demo,
    }
}

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        done("Room", room_demo),
        done("AppWidth", app_width_demo),
        done("Breakpoints", breakpoints_demo),
        done("Steady", steady_demo),
    ]
}

/// A yes or no message.
fn yes_no(value: bool) -> Msg {
    Msg::key(if value {
        "gallery-layout-yes"
    } else {
        "gallery-layout-no"
    })
}

/// One line of secondary text.
fn line(cx: &App, text: Msg) -> AnyElement {
    let theme = cx.theme();
    div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_primary)
        .child(text.resolve())
        .into_any_element()
}

/// Every step with its minimum width and the helper results.
fn ladder_rows(cx: &App) -> StateRow {
    let mut row = StateRow::new();
    for step in Room::ALL {
        let text = Msg::key("gallery-layout-step")
            .arg("step", format!("{step:?}"))
            .arg("min", f64::from(room_min_width(step)));
        let helpers = Msg::key("gallery-layout-helpers")
            .arg("room", format!("{step:?}"))
            .arg("compact", yes_no(step.is_compact()).resolve().to_string())
            .arg(
                "regular",
                yes_no(step.at_least(Room::Regular)).resolve().to_string(),
            )
            .arg("classic", format!("{:?}", step.classic()));
        row = row.state(text, line(cx, helpers));
    }
    row
}

/// One probe per step, each showing its own classification and a text case.
fn probes(cx: &App) -> Vec<AnyElement> {
    let bp = Breakpoints::default();
    Room::ALL
        .into_iter()
        .map(|step| {
            let width = room_min_width(step);
            WidthProbe::new(step)
                .child(line(
                    cx,
                    Msg::key("gallery-layout-probe-result")
                        .arg("width", f64::from(width))
                        .arg("room", format!("{:?}", Room::from_width(width, &bp))),
                ))
                .child(line(cx, Msg::key("gallery-layout-short")))
                .child(line(cx, Msg::key("gallery-layout-long")))
                .into_any_element()
        })
        .collect()
}

/// A column with the shared notes under a demo body.
fn page(cx: &App, body: Vec<AnyElement>) -> AnyElement {
    let gap = px(cx.theme().metrics.spacing_3);
    div()
        .flex()
        .flex_col()
        .gap(gap)
        .children(body)
        .child(Note::new("gallery-layout-keys"))
        .into_any_element()
}

fn room_demo(window: &mut Window, cx: &mut App) -> AnyElement {
    let width = f32::from(window.viewport_size().width);
    let room = Room::from_width(width, &Breakpoints::default());
    let mut body = vec![
        Note::new("gallery-layout-ladder").into_any_element(),
        ladder_rows(cx).into_any_element(),
        line(
            cx,
            Msg::key("gallery-readout")
                .arg("room", format!("{room:?}"))
                .arg(
                    "app_width",
                    format!("{:?}", AppWidth::from_width(width, &Breakpoints::default())),
                )
                .arg("width", f64::from(width)),
        ),
        Note::new("gallery-layout-probe-note").into_any_element(),
    ];
    body.extend(probes(cx));
    page(cx, body)
}

fn app_width_demo(window: &mut Window, cx: &mut App) -> AnyElement {
    let width = f32::from(window.viewport_size().width);
    let app_width = AppWidth::from_width(width, &Breakpoints::default());
    let states = AppWidth::ALL
        .into_iter()
        .fold(StateRow::new(), |row, step| {
            row.state(
                Msg::key("gallery-layout-step")
                    .arg("step", format!("{step:?}"))
                    .arg("min", f64::from(room_min_width(Room::ALL[step as usize]))),
                line(cx, Msg::literal(if step == app_width { "●" } else { "○" })),
            )
        });
    page(
        cx,
        vec![
            states.into_any_element(),
            line(
                cx,
                Msg::key("gallery-layout-live")
                    .arg("width", f64::from(width))
                    .arg("app_width", format!("{app_width:?}"))
                    .arg("classic", format!("{:?}", app_width.classic())),
            ),
        ],
    )
}

fn breakpoints_demo(_window: &mut Window, cx: &mut App) -> AnyElement {
    let custom = Breakpoints::new(0.0, 100.0, 200.0, 300.0, 400.0, 500.0);
    let samples = [0.0, 99.0, 100.0, 250.0, 499.0, 500.0];
    let mut body = vec![Note::new("gallery-layout-ladder").into_any_element()];
    body.extend(samples.into_iter().map(|width| {
        line(
            cx,
            Msg::key("gallery-layout-custom")
                .arg("width", f64::from(width))
                .arg("room", format!("{:?}", Room::from_width(width, &custom))),
        )
    }));
    body.push(ladder_rows(cx).into_any_element());
    page(cx, body)
}

fn steady_demo(_window: &mut Window, cx: &mut App) -> AnyElement {
    let mut steady = Steady::new(STEADY_INPUTS[0]);
    let mut body = vec![Note::new("gallery-layout-steady-note").into_any_element()];
    for input in &STEADY_INPUTS[1..] {
        let moved = steady.set(*input);
        body.push(line(
            cx,
            Msg::key("gallery-layout-steady")
                .arg("input", f64::from(*input))
                .arg("value", f64::from(steady.get()))
                .arg("moved", yes_no(moved).resolve().to_string()),
        ));
    }
    page(cx, body)
}
