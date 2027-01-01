//! Demos of the Shells group (owner: shell kit stream).
//!
//! Each demo runs the arrangement of a kit preset (`ShellSpec::arrange`) on
//! stand-in parts, so what is drawn is the real layout code of the preset, at
//! a fixed stage size. A shell itself reads the whole window, so the stage
//! shows the arrangement, not the live window behavior.

use greece::gpui::{AnyElement, App, Edges, IntoElement, ParentElement, Styled, Window, div, px};
use greece::shell::kit::modules::{Content, Floating, FootingBar, Nav, Sides, TitleBar};
use greece::shell::kit::{
    Parts, ShellCx, ShellSpec, centered, fullscreen, sidebar, split, workspace,
};
use greece::{AppWidth, Msg, Room, ThemeContextExt as _};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow};

/// Stage size in logical pixels.
const STAGE_W: f32 = 520.0;
const STAGE_H: f32 = 220.0;

/// The parts a demo puts on the stage.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Nav,
    Left,
    Right,
    Footing,
    Floating,
}

impl Part {
    fn key(self) -> &'static str {
        match self {
            Part::Nav => "gallery-shells-part-nav",
            Part::Left => "gallery-shells-part-left",
            Part::Right => "gallery-shells-part-right",
            Part::Footing => "gallery-shells-part-footing",
            Part::Floating => "gallery-shells-part-floating",
        }
    }
}

/// A labeled box standing in for a module's element.
fn block(cx: &App, key: &'static str) -> AnyElement {
    let theme = cx.theme();
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .border(px(theme.metrics.border_width))
        .border_color(theme.border)
        .bg(theme.surface)
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(Msg::key(key).resolve())
        .into_any_element()
}

/// A fixed-size box of `block`, so side parts have a width.
fn sized(cx: &App, key: &'static str, width: Option<f32>, height: Option<f32>) -> AnyElement {
    let mut cell = div().flex_none();
    cell = match width {
        Some(width) => cell.w(px(width)).h_full(),
        None => cell.w_full(),
    };
    if let Some(height) = height {
        cell = cell.h(px(height));
    }
    cell.child(block(cx, key)).into_any_element()
}

/// Runs `spec`'s arrangement on stand-in parts.
fn stage(mut spec: ShellSpec, present: &[Part], window: &mut Window, cx: &mut App) -> AnyElement {
    let content = div()
        .flex_1()
        .min_w_0()
        .h_full()
        .child(block(cx, "gallery-shells-part-content"))
        .into_any_element();
    let mut parts = Parts::new(Room::Wide, AppWidth::Wide, Edges::default()).with_content(content);
    for part in present {
        let element = match part {
            Part::Nav => sized(cx, part.key(), Some(90.0), None),
            Part::Left | Part::Right => sized(cx, part.key(), Some(90.0), None),
            Part::Footing => sized(cx, part.key(), None, Some(28.0)),
            Part::Floating => div()
                .absolute()
                .right(px(12.0))
                .bottom(px(40.0))
                .w(px(110.0))
                .h(px(50.0))
                .child(block(cx, part.key()))
                .into_any_element(),
        };
        parts = match part {
            Part::Nav => parts.with_nav(element),
            Part::Left => parts.with_left(element),
            Part::Right => parts.with_right(element),
            Part::Footing => parts.with_footing(element),
            Part::Floating => parts.with_floating(element),
        };
    }
    let arranged = spec.arrange(&mut parts, &mut ShellCx { window, app: cx });
    div()
        .relative()
        .w(px(STAGE_W))
        .h(px(STAGE_H))
        .overflow_hidden()
        .child(arranged)
        .into_any_element()
}

fn entry(name: &'static str, demo: crate::catalog::DemoFn) -> Entry {
    Entry {
        name,
        group: Group::Shells,
        status: Status::Done,
        agent: 0,
        demo,
    }
}

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        entry("Fullscreen", fullscreen_demo),
        entry("Centered", centered_demo),
        entry("Sidebar", sidebar_demo),
        entry("Split", split_demo),
        entry("Workspace", workspace_demo),
        entry("Custom compose", custom_demo),
    ]
}

fn fullscreen_demo(window: &mut Window, cx: &mut App) -> AnyElement {
    let states = StateRow::new().state(
        "gallery-shells-state-all-parts",
        stage(fullscreen(), &[], window, cx),
    );
    DemoFrame::new("Fullscreen", Status::Done)
        .child(states)
        .child(Note::new("gallery-shells-note-fullscreen"))
        .into_any_element()
}

fn centered_demo(window: &mut Window, cx: &mut App) -> AnyElement {
    let states = StateRow::new()
        .state(
            "gallery-shells-state-narrow-column",
            stage(centered(px(240.0)), &[], window, cx),
        )
        .state(
            "gallery-shells-state-wide-column",
            stage(centered(px(420.0)), &[], window, cx),
        );
    DemoFrame::new("Centered", Status::Done)
        .child(states)
        .child(Note::new("gallery-shells-note-centered"))
        .into_any_element()
}

fn sidebar_demo(window: &mut Window, cx: &mut App) -> AnyElement {
    let states = StateRow::new()
        .state(
            "gallery-shells-state-all-parts",
            stage(sidebar(), &[Part::Nav, Part::Footing], window, cx),
        )
        .state(
            "gallery-shells-state-no-footing",
            stage(sidebar(), &[Part::Nav], window, cx),
        );
    DemoFrame::new("Sidebar", Status::Done)
        .child(states)
        .child(Note::new("gallery-shells-note-sidebar"))
        .into_any_element()
}

fn split_demo(window: &mut Window, cx: &mut App) -> AnyElement {
    let states = StateRow::new()
        .state(
            "gallery-shells-state-all-parts",
            stage(
                split(),
                &[Part::Left, Part::Right, Part::Footing],
                window,
                cx,
            ),
        )
        .state(
            "gallery-shells-state-left-only",
            stage(split(), &[Part::Left, Part::Footing], window, cx),
        );
    DemoFrame::new("Split", Status::Done)
        .child(states)
        .child(Note::new("gallery-shells-note-split"))
        .into_any_element()
}

fn workspace_demo(window: &mut Window, cx: &mut App) -> AnyElement {
    let all = [Part::Nav, Part::Right, Part::Footing, Part::Floating];
    let states = StateRow::new()
        .state(
            "gallery-shells-state-all-parts",
            stage(workspace(), &all, window, cx),
        )
        .state(
            "gallery-shells-state-left-panel",
            stage(workspace(), &[Part::Left, Part::Footing], window, cx),
        )
        .state(
            "gallery-shells-state-modified",
            stage(
                workspace().content(Content::new().scroll(true).max_width(px(300.0))),
                &[Part::Nav, Part::Footing],
                window,
                cx,
            ),
        );
    DemoFrame::new("Workspace", Status::Done)
        .child(states)
        .child(Note::new("gallery-shells-note-workspace"))
        .into_any_element()
}

/// A bespoke shell: the modules you want, arranged by `compose`.
fn custom() -> ShellSpec {
    ShellSpec::new("Quad")
        .title_bar(TitleBar::hidden())
        .nav(Nav::from_metadata())
        .sides(Sides::adaptive())
        .content(Content::new().scroll(true))
        .footing(FootingBar::bar())
        .floating(Floating::new())
        .compose(|parts, _cx| {
            let mut row = div().flex().flex_row().flex_1().min_w_0();
            if let Some(right) = parts.right() {
                row = row.child(right);
            }
            row = row.child(parts.content());
            if let Some(left) = parts.left() {
                row = row.child(left);
            }
            let mut root = div().flex().flex_col().size_full().child(row);
            if let Some(footing) = parts.footing() {
                root = root.child(footing);
            }
            root.into_any_element()
        })
}

fn custom_demo(window: &mut Window, cx: &mut App) -> AnyElement {
    let states = StateRow::new().state(
        "gallery-shells-state-mirrored",
        stage(
            custom(),
            &[Part::Left, Part::Right, Part::Footing],
            window,
            cx,
        ),
    );
    DemoFrame::new("Custom compose", Status::Done)
        .child(states)
        .child(Note::new("gallery-shells-note-custom"))
        .into_any_element()
}
