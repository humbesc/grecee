//! Demos of the Feedback group (owner: agent 13).
//!
//! One demo per component with the states of plan 14.8: every kind, a long
//! and a short text, the toast on a busy stage (it is translucent), a live
//! readout for the one callback (dismiss) and a note naming the keys.

use crate::state::keyed_state;
use greece::gpui::{
    AnyElement, App, Entity, IntoElement, ParentElement, SharedString, Styled, Window, div, px,
};
use greece::{
    Badge, EmptyState, FeedbackKind, Hint, Initials, Msg, Notice, Skeleton, Spinner,
    ThemeContextExt as _, ToastCard,
};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow, SurfaceStage};

const DONE: Status = Status::Done;

/// Width of a demo cell that holds a full-width component.
const CELL_WIDTH: f32 = 320.0;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    let entry = |name, demo| Entry {
        name,
        group: Group::Feedback,
        status: DONE,
        agent: 13,
        demo,
    };
    vec![
        entry("Toast", toast),
        entry("Notice", notice),
        entry("Badge", badge),
        entry("Skeleton", skeleton),
        entry("Spinner", spinner),
        entry("EmptyState", empty_state),
        entry("Hint", hint),
    ]
}

const KINDS: [(&str, FeedbackKind); 4] = [
    ("gallery-feedback-kind-info", FeedbackKind::Info),
    ("gallery-feedback-kind-success", FeedbackKind::Success),
    ("gallery-feedback-kind-warning", FeedbackKind::Warning),
    ("gallery-feedback-kind-error", FeedbackKind::Error),
];

fn cell(content: impl IntoElement) -> impl IntoElement {
    div().w(px(CELL_WIDTH)).child(content)
}

fn counter(window: &mut Window, cx: &mut App, key: &'static str) -> (Entity<u32>, u32) {
    let state = keyed_state(window, key, cx, |_, _| 0u32);
    let value = *state.read(cx);
    (state, value)
}

fn readout(cx: &App, value: u32) -> AnyElement {
    let theme = cx.theme();
    div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(
            Msg::key("gallery-feedback-readout-dismissed")
                .arg("count", value as i64)
                .resolve(),
        )
        .into_any_element()
}

fn toast(window: &mut Window, cx: &mut App) -> AnyElement {
    let (dismissed, count) = counter(window, cx, "toast-dismissed");
    let mut row = StateRow::new();
    for (label, kind) in KINDS {
        row = row.state(
            label,
            cell(
                ToastCard::new(
                    SharedString::from(format!("toast-{label}")),
                    Msg::key("gallery-feedback-message"),
                )
                .kind(kind),
            ),
        );
    }
    let row = row
        .state(
            "gallery-feedback-state-title-action",
            cell(
                ToastCard::new("toast-full", Msg::key("gallery-feedback-message"))
                    .title("gallery-feedback-title")
                    .kind(FeedbackKind::Success)
                    .action("gallery-feedback-action", |_, _, _| {}),
            ),
        )
        .state(
            "gallery-feedback-state-short",
            cell(ToastCard::new("toast-short", Msg::literal("OK"))),
        )
        .state(
            "gallery-feedback-state-long",
            cell(
                ToastCard::new("toast-long", Msg::key("gallery-feedback-message-long"))
                    .kind(FeedbackKind::Warning),
            ),
        )
        .state(
            "gallery-feedback-state-live",
            div()
                .flex()
                .flex_col()
                .child(cell(
                    ToastCard::new("toast-live", Msg::key("gallery-feedback-message")).on_dismiss(
                        move |_, _, cx| {
                            dismissed.update(cx, |n, cx| {
                                *n += 1;
                                cx.notify();
                            })
                        },
                    ),
                ))
                .child(readout(cx, count)),
        );
    let mut stage = SurfaceStage::new();
    stage = stage.child(cell(
        ToastCard::new("toast-stage", Msg::key("gallery-feedback-message"))
            .kind(FeedbackKind::Info)
            .on_dismiss(|_, _, _| {}),
    ));
    DemoFrame::new("Toast", DONE)
        .child(row)
        .child(Note::new("gallery-feedback-note-stage"))
        .child(stage)
        .child(Note::new("gallery-feedback-note-toast"))
        .into_any_element()
}

fn notice(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let mut row = StateRow::new();
    for (label, kind) in KINDS {
        row = row.state(
            label,
            cell(
                Notice::new(
                    SharedString::from(format!("notice-{label}")),
                    Msg::key("gallery-feedback-message"),
                )
                .kind(kind),
            ),
        );
    }
    let row = row
        .state(
            "gallery-feedback-state-title",
            cell(
                Notice::new("notice-title", Msg::key("gallery-feedback-message"))
                    .title("gallery-feedback-title"),
            ),
        )
        .state(
            "gallery-feedback-state-failed",
            cell(Notice::new("notice-failed", Msg::key("gallery-feedback-message")).failed()),
        )
        .state(
            "gallery-feedback-state-centered",
            cell(
                Notice::new("notice-centered", Msg::key("gallery-feedback-message"))
                    .title("gallery-feedback-title")
                    .centered(),
            ),
        )
        .state(
            "gallery-feedback-state-short",
            cell(Notice::new("notice-short", Msg::literal("OK"))),
        )
        .state(
            "gallery-feedback-state-long",
            cell(Notice::new(
                "notice-long",
                Msg::key("gallery-feedback-message-long"),
            )),
        );
    DemoFrame::new("Notice", DONE)
        .child(row)
        .child(Note::new("gallery-feedback-note-notice"))
        .into_any_element()
}

fn badge(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let mut row = StateRow::new().state(
        "gallery-feedback-kind-neutral",
        Badge::new("badge-neutral", Msg::literal("12")),
    );
    for (label, kind) in KINDS {
        row = row.state(
            label,
            Badge::new(
                SharedString::from(format!("badge-{label}")),
                Msg::literal("12"),
            )
            .kind(kind),
        );
    }
    let row = row
        .state(
            "gallery-feedback-state-flag",
            Badge::new("badge-flag", Msg::literal("E"))
                .flag()
                .aria_label("gallery-feedback-flag-name"),
        )
        .state(
            "gallery-feedback-state-short",
            Badge::new("badge-short", Msg::literal("1")),
        )
        .state(
            "gallery-feedback-state-long",
            Badge::new("badge-long", Msg::key("gallery-feedback-badge-long")),
        );
    DemoFrame::new("Badge", DONE)
        .child(row)
        .child(Note::new("gallery-feedback-note-badge"))
        .into_any_element()
}

fn skeleton(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let row = StateRow::new()
        .state(
            "gallery-feedback-state-line",
            cell(Skeleton::new("sk-line")),
        )
        .state(
            "gallery-feedback-state-short",
            Skeleton::new("sk-short").width(px(40.0)),
        )
        .state(
            "gallery-feedback-state-block",
            Skeleton::new("sk-block").width(px(160.0)).height(px(80.0)),
        )
        .state(
            "gallery-feedback-state-circle",
            Skeleton::new("sk-circle").circle(px(40.0)),
        )
        .state(
            "gallery-feedback-state-initials",
            Initials::new("sk-initials", Msg::literal("Ada Lovelace")),
        )
        .state(
            "gallery-feedback-state-initials-one",
            Initials::new("sk-initials-one", Msg::literal("plato")).size(px(28.0)),
        );
    DemoFrame::new("Skeleton", DONE)
        .child(row)
        .child(Note::new("gallery-feedback-note-skeleton"))
        .into_any_element()
}

fn spinner(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let row = StateRow::new()
        .state(
            "gallery-feedback-state-default",
            Spinner::with_id("sp-default"),
        )
        .state(
            "gallery-feedback-state-small",
            Spinner::with_id("sp-small").size(px(16.0)),
        )
        .state(
            "gallery-feedback-state-large",
            Spinner::with_id("sp-large").size(px(48.0)),
        )
        .state(
            "gallery-feedback-state-label",
            Spinner::with_id("sp-label").show_label(true),
        )
        .state(
            "gallery-feedback-state-long",
            div().w(px(CELL_WIDTH)).child(
                Spinner::with_id("sp-long")
                    .label("gallery-feedback-message-long")
                    .show_label(true),
            ),
        );
    DemoFrame::new("Spinner", DONE)
        .child(row)
        .child(Note::new("gallery-feedback-note-spinner"))
        .into_any_element()
}

fn empty_state(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let framed = |content: EmptyState| div().w(px(CELL_WIDTH)).h(px(140.0)).child(content);
    let row = StateRow::new()
        .state(
            "gallery-feedback-state-default",
            framed(EmptyState::new("es-default")),
        )
        .state(
            "gallery-feedback-state-reason",
            framed(EmptyState::new("es-reason").reason("gallery-feedback-reason")),
        )
        .state(
            "gallery-feedback-state-short",
            framed(EmptyState::new("es-short").label(Msg::literal("-"))),
        )
        .state(
            "gallery-feedback-state-long",
            framed(
                EmptyState::new("es-long")
                    .label("gallery-feedback-message-long")
                    .reason("gallery-feedback-message-long"),
            ),
        );
    DemoFrame::new("EmptyState", DONE)
        .child(row)
        .child(Note::new("gallery-feedback-note-empty"))
        .into_any_element()
}

fn hint(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let row = StateRow::new()
        .state(
            "gallery-feedback-state-default",
            Hint::new("hint-default", "gallery-feedback-tip"),
        )
        .state(
            "gallery-feedback-state-long",
            Hint::new("hint-long", "gallery-feedback-message-long"),
        );
    DemoFrame::new("Hint", DONE)
        .child(row)
        .child(Note::new("gallery-feedback-note-hint"))
        .into_any_element()
}
