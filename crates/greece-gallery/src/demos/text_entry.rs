//! Demos of the Text entry group (owner: agent 9).
//!
//! Each demo shows every state of plan 14.8: empty, filled, disabled, invalid,
//! long and short text, a live readout of the value the caller holds, and a
//! note naming the keys that work.

use crate::state::keyed_state;
use greece::gpui::{AnyElement, App, Entity, IntoElement, ParentElement, Styled, Window, div, px};
use greece::ui::blocks::{Control as _, FieldBox as _};
use greece::{Field, Form, Msg, OtpInput, TextInput, ThemeContextExt as _};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    let entry = |name, demo| Entry {
        name,
        group: Group::TextEntry,
        status: Status::Done,
        agent: 9,
        demo,
    };
    vec![
        entry("TextInput", text_input),
        entry("OtpInput", otp_input),
        entry("Form", form),
        entry("Field", field),
    ]
}

/// A value the demo holds for the component, kept across frames.
fn model(window: &mut Window, cx: &mut App, key: &'static str, initial: &str) -> Entity<String> {
    let initial = initial.to_owned();
    keyed_state(window, key, cx, move |_, _| initial)
}

/// Wires a [`TextInput`] to a held value, with no spoken name of its own.
/// Use it inside [`Field::labelled`], which names it.
fn input(id: &'static str, value: &Entity<String>, cx: &App) -> TextInput {
    let store = value.clone();
    TextInput::new(id, value.read(cx).clone()).on_change(move |next, _window, cx| {
        store.update(cx, |value, cx| {
            *value = next;
            cx.notify();
        });
    })
}

/// [`input`] with a spoken name, for a bare input outside a field. A
/// `TextInput` with no label, placeholder or name trips a debug assert.
fn bound(id: &'static str, value: &Entity<String>, cx: &App) -> TextInput {
    input(id, value, cx).aria_label(Msg::key("gallery-text-entry-input-name"))
}

/// A column of fixed width, so states line up.
fn column(children: impl IntoIterator<Item = AnyElement>) -> AnyElement {
    div()
        .w(px(280.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .children(children)
        .into_any_element()
}

/// The caller-held value, shown under a controlled component.
fn readout(value: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(
            Msg::key("gallery-text-entry-readout")
                .arg("value", value.to_owned())
                .resolve(),
        )
        .into_any_element()
}

fn text_input(window: &mut Window, cx: &mut App) -> AnyElement {
    let live = model(window, cx, "te-live", "Hello");
    let multi = model(window, cx, "te-multi", "First line\nSecond line");
    let clear = model(window, cx, "te-clear", "clear me");
    let long = model(
        window,
        cx,
        "te-long",
        "A very long value that does not fit in the field and must be clipped, never wrapped",
    );
    let short = model(window, cx, "te-short", "a");
    let empty = model(window, cx, "te-empty", "");
    let sub = model(window, cx, "te-submit", "");
    let live_text = live.read(cx).clone();
    let states = StateRow::new()
        .state(
            "gallery-text-entry-state-placeholder",
            column([bound("te-empty-input", &empty, cx)
                .placeholder(Msg::key("gallery-text-entry-placeholder"))
                .into_any_element()]),
        )
        .state(
            "gallery-text-entry-state-live",
            column([
                bound("te-live-input", &live, cx).into_any_element(),
                readout(&live_text, cx),
            ]),
        )
        .state(
            "gallery-text-entry-state-disabled",
            column([TextInput::new("te-disabled", "Disabled")
                .aria_label(Msg::key("gallery-text-entry-input-name"))
                .disabled(true)
                .into_any_element()]),
        )
        .state(
            "gallery-text-entry-state-invalid",
            column([bound("te-invalid", &short, cx)
                .invalid(true)
                .into_any_element()]),
        )
        .state(
            "gallery-text-entry-state-readonly",
            column([TextInput::new("te-readonly", "Read only")
                .aria_label(Msg::key("gallery-text-entry-input-name"))
                .into_any_element()]),
        )
        .state(
            "gallery-text-entry-state-long",
            column([bound("te-long-input", &long, cx).into_any_element()]),
        )
        .state(
            "gallery-text-entry-state-clear",
            column([bound("te-clear-input", &clear, cx)
                .clearable()
                .prefix("\u{1F50D}")
                .suffix("kg")
                .into_any_element()]),
        )
        .state(
            "gallery-text-entry-state-multiline",
            column([bound("te-multi-input", &multi, cx)
                .multiline(4)
                .into_any_element()]),
        )
        .state(
            "gallery-text-entry-state-submit",
            column([
                bound("te-submit-input", &sub, cx)
                    .on_submit({
                        let sub = sub.clone();
                        move |_, _window, cx| {
                            sub.update(cx, |value, cx| {
                                value.clear();
                                cx.notify();
                            })
                        }
                    })
                    .into_any_element(),
                Note::new("gallery-text-entry-note-submit").into_any_element(),
            ]),
        );
    DemoFrame::new("TextInput", Status::Done)
        .child(states)
        .child(Note::new("gallery-text-entry-note-keys"))
        .into_any_element()
}

fn otp_input(window: &mut Window, cx: &mut App) -> AnyElement {
    let live = model(window, cx, "otp-live", "12");
    let full = model(window, cx, "otp-full", "123456");
    let alpha = model(window, cx, "otp-alpha", "a1");
    let bind = |id: &'static str, value: &Entity<String>, len: usize, cx: &App| {
        let store = value.clone();
        OtpInput::new(id, value.read(cx).clone(), len).on_change(move |next, _window, cx| {
            store.update(cx, |value, cx| {
                *value = next;
                cx.notify();
            });
        })
    };
    let live_text = live.read(cx).clone();
    let states = StateRow::new()
        .state(
            "gallery-text-entry-state-live",
            column([
                bind("otp-live-input", &live, 6, cx).into_any_element(),
                readout(&live_text, cx),
            ]),
        )
        .state(
            "gallery-text-entry-state-full",
            column([bind("otp-full-input", &full, 6, cx).into_any_element()]),
        )
        .state(
            "gallery-text-entry-state-invalid",
            column([bind("otp-bad-input", &full, 6, cx)
                .invalid(true)
                .into_any_element()]),
        )
        .state(
            "gallery-text-entry-state-alnum",
            column([bind("otp-alpha-input", &alpha, 4, cx)
                .alphanumeric()
                .into_any_element()]),
        )
        .state(
            "gallery-text-entry-state-disabled",
            column([OtpInput::new("otp-disabled", "12", 6)
                .disabled(true)
                .into_any_element()]),
        )
        .state(
            "gallery-text-entry-state-short",
            column([OtpInput::new("otp-short", "", 1).into_any_element()]),
        );
    DemoFrame::new("OtpInput", Status::Done)
        .child(states)
        .child(Note::new("gallery-text-entry-note-otp-keys"))
        .into_any_element()
}

fn field(window: &mut Window, cx: &mut App) -> AnyElement {
    let email = model(window, cx, "fd-email", "ada");
    let bad = !email.read(cx).contains('@');
    let states = StateRow::new()
        .state(
            "gallery-text-entry-state-hint",
            column([
                Field::labelled("fd-plain", TextInput::new("fd-plain-input", "Ada"))
                    .label("gallery-text-entry-field-name")
                    .hint("gallery-text-entry-field-hint")
                    .into_any_element(),
            ]),
        )
        .state(
            "gallery-text-entry-state-error",
            column([
                Field::labelled("fd-error", input("fd-email-input", &email, cx).invalid(bad))
                    .label("gallery-text-entry-field-email")
                    .hint("gallery-text-entry-field-hint")
                    .error_if(bad, "gallery-text-entry-field-error")
                    .required(true)
                    .into_any_element(),
            ]),
        )
        .state(
            "gallery-text-entry-state-short",
            column([
                Field::labelled("fd-bare", TextInput::new("fd-bare-input", ""))
                    .label("gallery-text-entry-input-name")
                    .into_any_element(),
            ]),
        );
    DemoFrame::new("Field", Status::Done)
        .child(states)
        .child(Note::new("gallery-text-entry-note-field"))
        .into_any_element()
}

fn form(window: &mut Window, cx: &mut App) -> AnyElement {
    let name = model(window, cx, "fm-name", "");
    let note = model(window, cx, "fm-note", "");
    let result = model(window, cx, "fm-result", "");
    let say = |text: &'static str| {
        let result = result.clone();
        move |_: &mut Window, cx: &mut App| {
            result.update(cx, |value, cx| {
                *value = Msg::key(text).resolve().to_string();
                cx.notify();
            })
        }
    };
    let result_text = result.read(cx).clone();
    let body = Form::new("fm")
        .on_submit(say("gallery-text-entry-form-submitted"))
        .on_dismiss(say("gallery-text-entry-form-dismissed"))
        .child(
            Field::labelled("fm-name-field", input("fm-name-input", &name, cx))
                .label("gallery-text-entry-field-name")
                .required(true),
        )
        .child(
            Field::labelled("fm-note-field", input("fm-note-input", &note, cx))
                .label("gallery-text-entry-field-note")
                .hint("gallery-text-entry-field-hint"),
        );
    DemoFrame::new("Form", Status::Done)
        .child(column([body.into_any_element(), readout(&result_text, cx)]))
        .child(Note::new("gallery-text-entry-note-form"))
        .into_any_element()
}
