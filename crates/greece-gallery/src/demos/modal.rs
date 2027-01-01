//! Demos of the Modal group (owner: agent 12).
//!
//! Static stages show every size, alert, and dismiss policy on a busy
//! background (the scrim and card are translucent), with a short and a long
//! body. The live stage is a host entity that implements the core `Overlay`
//! trait and fades with `Presence`; its readout shows the open flag the host
//! holds. Keys: Escape dismisses, Tab and Shift-Tab cycle inside the dialog.

use std::time::Instant;

use greece::gpui::{
    AnyElement, App, Context, Entity, FocusHandle, IntoElement, ParentElement, Render, Styled,
    Window, div, px,
};
use greece::motion::{FrameClock, MotionSettings, Presence};
use greece::overlay::Overlay;
use greece::{Button, ButtonVariant, Modal, ModalSize, Msg, ThemeContextExt as _};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow, SurfaceStage};

/// Height of the stage a demo modal fills, in logical pixels. Demo geometry.
const STAGE_HEIGHT: f32 = 300.0;
/// Extra width around the card so the scrim shows on both sides. Demo geometry.
const STAGE_MARGIN: f32 = 48.0;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![Entry {
        name: "Modal",
        group: Group::Modal,
        status: Status::Done,
        agent: 12,
        demo: modal,
    }]
}

/// A stage the modal fills, sized to the card of `size`.
fn stage(size: ModalSize, modal: Modal) -> impl IntoElement {
    SurfaceStage::new().child(
        div()
            .relative()
            .w(px(size.width() + STAGE_MARGIN))
            .h(px(STAGE_HEIGHT))
            .child(modal),
    )
}

fn sample(id: &'static str, size: ModalSize, body: &'static str) -> Modal {
    Modal::new(id, "gallery-modal-title")
        .size(size)
        .child(Msg::key(body).resolve())
        .action(Button::new((id, 1usize), "OK").variant(ButtonVariant::Primary))
}

/// A modal that asks for a decision and ignores Escape and scrim clicks.
fn strict() -> Modal {
    sample("modal-strict", ModalSize::Small, "gallery-modal-body-short")
        .alert(true)
        .dismiss_on_escape(false)
        .dismiss_on_scrim(false)
}

/// Host of the live demo: holds the open flag and the fade.
struct ModalHost {
    open: bool,
    presence: Presence,
    clock: FrameClock,
    opener: FocusHandle,
    confirm: FocusHandle,
}

impl ModalHost {
    fn new(cx: &mut Context<Self>) -> Self {
        let motion = cx.theme().metrics.motion;
        Self {
            open: true,
            presence: Presence::new(true, motion.enter_ms, motion.exit_ms),
            clock: FrameClock::new(),
            opener: cx.focus_handle(),
            confirm: cx.focus_handle(),
        }
    }

    fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        cx.notify();
    }
}

impl Overlay for ModalHost {
    fn open(&self, _window: &Window, _cx: &App) -> bool {
        self.open
    }
}

impl Render for ModalHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.presence.set_present(self.open);
        let dt = self.clock.tick(Instant::now());
        self.presence.advance(dt, &MotionSettings::from_app(cx));
        self.presence.request_frame(window);

        let host = cx.entity();
        let theme = cx.theme();
        let open_host = host.clone();
        let opener = Button::new("modal-live-open", "gallery-modal-open")
            .focus_handle(&self.opener)
            .on_click(move |_, _, cx| open_host.update(cx, |h, cx| h.set_open(true, cx)));
        let mut live = div()
            .relative()
            .w(px(ModalSize::Medium.width() + STAGE_MARGIN))
            .h(px(STAGE_HEIGHT));
        if self.presence.mounted() {
            let close_host = host.clone();
            let dismiss_host = host.clone();
            live = live.child(
                Modal::new("modal-live", "gallery-modal-title")
                    .child(Msg::key("gallery-modal-body-long").resolve())
                    .action(
                        Button::new("modal-live-ok", "OK")
                            .focus_handle(&self.confirm)
                            .on_click(move |_, _, cx| {
                                close_host.update(cx, |h, cx| h.set_open(false, cx))
                            }),
                    )
                    .tab_stop(self.confirm.clone())
                    .initial_focus(&self.confirm)
                    .return_focus(&self.opener)
                    .opacity(self.presence.opacity())
                    .on_dismiss(move |_, cx| {
                        dismiss_host.update(cx, |h, cx| h.set_open(false, cx))
                    }),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(theme.metrics.spacing_2))
            .child(SurfaceStage::new().child(live))
            .child(opener)
            .child(
                div()
                    .text_size(px(theme.metrics.font_size_sm))
                    .text_color(theme.text_secondary)
                    .child(
                        Msg::key("gallery-modal-readout")
                            .arg("value", self.open.to_string())
                            .resolve(),
                    ),
            )
    }
}

fn host(window: &mut Window, cx: &mut App) -> Entity<ModalHost> {
    window.use_keyed_state("modal-live-host", cx, |_, cx| ModalHost::new(cx))
}

fn modal(window: &mut Window, cx: &mut App) -> AnyElement {
    let live = host(window, cx);
    let states = StateRow::new()
        .state(
            "gallery-modal-state-small",
            stage(
                ModalSize::Small,
                sample("modal-small", ModalSize::Small, "gallery-modal-body-short"),
            ),
        )
        .state(
            "gallery-modal-state-medium",
            stage(
                ModalSize::Medium,
                sample(
                    "modal-medium",
                    ModalSize::Medium,
                    "gallery-modal-body-short",
                ),
            ),
        )
        .state(
            "gallery-modal-state-large",
            stage(
                ModalSize::Large,
                sample("modal-large", ModalSize::Large, "gallery-modal-body-short"),
            ),
        )
        .state(
            "gallery-modal-state-long",
            stage(
                ModalSize::Small,
                sample("modal-long", ModalSize::Small, "gallery-modal-body-long"),
            ),
        )
        .state(
            "gallery-modal-state-strict",
            stage(ModalSize::Small, strict()),
        )
        .state("gallery-modal-state-live", live);
    DemoFrame::new("Modal", Status::Done)
        .child(states)
        .child(Note::new("gallery-modal-note-keys"))
        .into_any_element()
}
