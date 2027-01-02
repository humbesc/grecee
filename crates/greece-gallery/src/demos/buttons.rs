//! Demos of the Buttons group (owner: agent 7).
//!
//! Button, IconButton, SplitButton and Kbd, each in every state of plan
//! 14.8: disabled, selected, toggled, expanded, long and short text, a frosted
//! stage, a live readout for the controlled ones, and a note on the keys.

use crate::state::keyed_state;
use greece::gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use greece::ui::blocks::Size;
use greece::{
    Button, ButtonShape, ButtonVariant, IconButton, Kbd, Msg, SplitButton, ThemeContextExt as _,
};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow, SurfaceStage};

const DONE: Status = Status::Done;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    let entry = |name, demo| Entry {
        name,
        group: Group::Buttons,
        status: DONE,
        agent: 7,
        demo,
    };
    vec![
        entry("Button", button),
        entry("IconButton", icon_button),
        entry("SplitButton", split_button),
        entry("Kbd", kbd),
    ]
}

/// A keyed boolean that lives as long as the window.
fn flag(window: &mut Window, cx: &mut App, key: &'static str) -> greece::gpui::Entity<bool> {
    keyed_state(window, key, cx, |_, _| false)
}

fn flip(state: &greece::gpui::Entity<bool>, cx: &mut App) {
    state.update(cx, |value, cx| {
        *value = !*value;
        cx.notify();
    });
}

fn variants() -> [(&'static str, ButtonVariant); 6] {
    [
        ("gallery-buttons-primary", ButtonVariant::Primary),
        ("gallery-buttons-secondary", ButtonVariant::Secondary),
        ("gallery-buttons-ghost", ButtonVariant::Ghost),
        ("gallery-buttons-quiet", ButtonVariant::Quiet),
        ("gallery-buttons-destructive", ButtonVariant::Destructive),
        ("gallery-buttons-outline", ButtonVariant::Outline),
    ]
}

fn label() -> Msg {
    Msg::key("gallery-buttons-sample")
}

fn readout(text: Msg, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(text.resolve())
        .into_any_element()
}

fn button(window: &mut Window, cx: &mut App) -> AnyElement {
    let mut enabled = StateRow::new();
    let mut disabled = StateRow::new();
    for (n, (key, variant)) in variants().into_iter().enumerate() {
        enabled = enabled.state(
            key,
            Button::bare(("b-on", n))
                .label(label())
                .variant(variant)
                .tooltip(Msg::key("gallery-buttons-tip")),
        );
        disabled = disabled.state(
            key,
            Button::bare(("b-off", n))
                .label(label())
                .variant(variant)
                .disabled(true),
        );
    }
    let sizes = StateRow::new()
        .state(
            "gallery-buttons-small",
            Button::bare("b-s").label(label()).size(Size::Sm),
        )
        .state(
            "gallery-buttons-default",
            Button::bare("b-m").label(label()),
        )
        .state(
            "gallery-buttons-large",
            Button::bare("b-l").label(label()).size(Size::Lg),
        );
    let content = StateRow::new()
        .state(
            "gallery-buttons-short",
            Button::bare("b-short").label(Msg::literal("Ok")),
        )
        .state(
            "gallery-buttons-long",
            div().w(px(200.0)).child(
                Button::bare("b-long")
                    .label(Msg::key("gallery-buttons-long-text"))
                    .shape(ButtonShape::Row),
            ),
        )
        .state(
            "gallery-buttons-slots",
            Button::bare("b-slots")
                .leading(div().child("\u{2605}"))
                .label(label())
                .detail(Msg::key("gallery-buttons-detail"))
                .aside(div().child("\u{203A}"))
                .status(cx.theme().success),
        )
        .state(
            "gallery-buttons-barred",
            Button::bare("b-bar")
                .shape(ButtonShape::Barred)
                .label(Msg::literal("\u{2630}"))
                .aria_label("Menu"),
        );
    let (sel, tog, exp, res) = (
        flag(window, cx, "btn-selected"),
        flag(window, cx, "btn-toggled"),
        flag(window, cx, "btn-expanded"),
        flag(window, cx, "btn-reserve"),
    );
    let (s, t, e, r) = (sel.clone(), tog.clone(), exp.clone(), res.clone());
    let (sv, tv, ev, rv) = (*sel.read(cx), *tog.read(cx), *exp.read(cx), *res.read(cx));
    let live = StateRow::new()
        .state(
            "gallery-buttons-selected",
            Button::bare("b-sel")
                .label(label())
                .selected(sv)
                .on_click(move |_, _, cx| flip(&s, cx)),
        )
        .state(
            "gallery-buttons-toggled",
            Button::bare("b-tog")
                .label(label())
                .toggled(tv)
                .on_click(move |_, _, cx| flip(&t, cx)),
        )
        .state(
            "gallery-buttons-expanded",
            Button::bare("b-exp")
                .label(label())
                .expanded(ev)
                .on_click(move |_, _, cx| flip(&e, cx)),
        )
        .state(
            "gallery-buttons-reserve",
            Button::bare("b-res")
                .label(Msg::key(if rv {
                    "gallery-buttons-loading"
                } else {
                    "gallery-buttons-go"
                }))
                .reserve([Msg::key("gallery-buttons-loading")])
                .on_click(move |_, _, cx| flip(&r, cx)),
        );
    let frosted = SurfaceStage::new().child(
        div()
            .flex()
            .flex_row()
            .gap(px(cx.theme().metrics.spacing_2))
            .child(Button::bare("b-glass").label(label()).frosted())
            .child(
                Button::bare("b-clear")
                    .label(label())
                    .variant(ButtonVariant::Ghost)
                    .backgroundless()
                    .hoverless(),
            )
            .child(
                Button::bare("b-tint")
                    .label(label())
                    .variant(ButtonVariant::Primary)
                    .tint(cx.theme().warning),
            ),
    );
    DemoFrame::new("Button", DONE)
        .child(enabled)
        .child(disabled)
        .child(sizes)
        .child(content)
        .child(live)
        .child(readout(
            Msg::key("gallery-buttons-readout")
                .arg("selected", i64::from(sv))
                .arg("toggled", i64::from(tv))
                .arg("expanded", i64::from(ev)),
            cx,
        ))
        .child(frosted)
        .child(Note::new("gallery-buttons-note-keys"))
        .into_any_element()
}

fn icon_button(window: &mut Window, cx: &mut App) -> AnyElement {
    let on = flag(window, cx, "ib-toggled");
    let (flip_on, value) = (on.clone(), *on.read(cx));
    let icon = "icons/demo.svg";
    let states = StateRow::new()
        .state(
            "gallery-buttons-default",
            IconButton::new("ib-1", icon, "Star").tooltip(Msg::literal("Star")),
        )
        .state(
            "gallery-buttons-disabled",
            IconButton::new("ib-2", icon, "Star").disabled(true),
        )
        .state(
            "gallery-buttons-toggled",
            IconButton::new("ib-3", icon, "Pin")
                .toggled(value)
                .on_click(move |_, _, cx| flip(&flip_on, cx)),
        )
        .state(
            "gallery-buttons-large",
            IconButton::new("ib-4", icon, "Star").control_size(Size::Lg),
        )
        .state(
            "gallery-buttons-small",
            IconButton::new("ib-5", icon, "Star").control_size(Size::Sm),
        );
    DemoFrame::new("IconButton", DONE)
        .child(states)
        .child(readout(
            Msg::key("gallery-buttons-readout-one").arg("on", i64::from(value)),
            cx,
        ))
        .child(Note::new("gallery-buttons-note-icon"))
        .into_any_element()
}

fn split_button(window: &mut Window, cx: &mut App) -> AnyElement {
    let open = flag(window, cx, "split-open");
    let (toggle, value) = (open.clone(), *open.read(cx));
    let states = StateRow::new()
        .state(
            "gallery-buttons-default",
            SplitButton::new("sp-1", label())
                .expanded(value)
                .on_menu(move |_, _, cx| flip(&toggle, cx)),
        )
        .state(
            "gallery-buttons-primary",
            SplitButton::new("sp-2", label()).variant(ButtonVariant::Primary),
        )
        .state(
            "gallery-buttons-disabled",
            SplitButton::new("sp-3", label()).disabled(true),
        )
        .state(
            "gallery-buttons-long",
            SplitButton::new("sp-4", Msg::key("gallery-buttons-long-text")),
        );
    DemoFrame::new("SplitButton", DONE)
        .child(states)
        .child(readout(
            Msg::key("gallery-buttons-readout-menu").arg("open", i64::from(value)),
            cx,
        ))
        .child(Note::new("gallery-buttons-note-split"))
        .into_any_element()
}

fn kbd(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let states = StateRow::new()
        .state(
            "gallery-buttons-short",
            Kbd::new("kbd-1", Msg::literal("K")),
        )
        .state(
            "gallery-buttons-combo",
            Kbd::new("kbd-2", Msg::literal("Mod+Shift+P")),
        )
        .state(
            "gallery-buttons-named",
            Kbd::new("kbd-3", Msg::literal("Esc")),
        )
        .state(
            "gallery-buttons-plus",
            Kbd::new("kbd-4", Msg::literal("Ctrl++")),
        );
    DemoFrame::new("Kbd", DONE)
        .child(states)
        .child(Note::new("gallery-buttons-note-kbd"))
        .into_any_element()
}
