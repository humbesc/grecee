//! Demos of the Motion group (owner: agent 3).
//!
//! Every animated demo is a small view that owns its motion state, ticks it
//! with a [`FrameClock`] on each render and asks for the next frame while it
//! moves. A readout shows the live value. Reduced motion and pace come from
//! the global gallery controls through `cx.motion_settings()`.
//! Keyboard: the demo buttons are plain mouse targets; the motion types have
//! no key handling of their own.

use crate::state::keyed_state;
use std::time::Instant;

use greece::gpui::{
    AnyElement, App, Context, Div, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement, Render, SharedString, StatefulInteractiveElement as _, Styled, Window, div, px,
};
use greece::motion::{
    Cascade, CubicBezier, Flight, FlightRect, FrameClock, HoverFade, MotionContextExt as _,
    MotionSettings, Presence, PressScale, PressStrength, Springs, ease_in_out_cubic,
    ease_out_cubic, ease_out_expo, smoothstep,
};
use greece::{Msg, Theme, ThemeContextExt as _};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{Note, StateRow};

/// Side of a demo box, in logical pixels. Local demo geometry, not a component size.
const BOX: f32 = 96.0;
/// Bars drawn per easing curve.
const PLOT_STEPS: usize = 12;
/// Height of a fully eased easing bar.
const PLOT_HEIGHT: f32 = 64.0;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    fn done(name: &'static str, demo: crate::catalog::DemoFn) -> Entry {
        Entry {
            name,
            group: Group::Motion,
            status: Status::Done,
            agent: 3,
            demo,
        }
    }
    vec![
        done("Easing", easing_demo),
        done("HoverFade", |w, cx| {
            keyed(w, cx, "motion-hover", HoverDemo::new)
        }),
        done("Presence", |w, cx| {
            keyed(w, cx, "motion-presence", PresenceDemo::new)
        }),
        done("PressScale", |w, cx| {
            keyed(w, cx, "motion-press", PressDemo::new)
        }),
        done("Flight", |w, cx| {
            keyed(w, cx, "motion-flight", FlightDemo::new)
        }),
        done("Cascade", |w, cx| {
            keyed(w, cx, "motion-cascade", CascadeDemo::new)
        }),
        done("Springs", |w, cx| {
            keyed(w, cx, "motion-springs", SpringsDemo::new)
        }),
    ]
}

/// Creates (once) and draws the state view of a demo.
fn keyed<V: Render>(
    window: &mut Window,
    cx: &mut App,
    key: &'static str,
    init: fn(&mut Context<V>) -> V,
) -> AnyElement {
    keyed_state(window, key, cx, move |_, cx| init(cx)).into_any_element()
}

/// Advances time for one demo view and returns the settings used.
fn tick(clock: &mut FrameClock, cx: &App) -> (f32, MotionSettings) {
    (clock.tick(Instant::now()), cx.motion_settings())
}

/// A labelled readout line, for example `amount: 0.42`.
fn readout(theme: &Theme, label: &'static str, value: f32) -> Div {
    div()
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_secondary)
        .child(SharedString::from(format!("{label}: {value:.2}")))
}

/// A demo box with a theme surface look.
fn stage_box(theme: &Theme) -> Div {
    div()
        .w(px(BOX))
        .h(px(BOX))
        .rounded(px(theme.metrics.radius_md))
        .border(px(theme.metrics.border_width))
        .border_color(theme.border)
        .bg(theme.surface)
        .text_color(theme.text_primary)
}

/// A clickable text button for a demo.
fn demo_button(
    theme: &Theme,
    id: &'static str,
    label: &'static str,
) -> greece::gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(theme.metrics.spacing_3))
        .py(px(theme.metrics.spacing_1))
        .rounded(px(theme.metrics.radius_sm))
        .border(px(theme.metrics.border_width))
        .border_color(theme.border)
        .bg(theme.surface_hover)
        .text_color(theme.text_primary)
        .child(Msg::key(label).resolve())
}

fn column(theme: &Theme) -> Div {
    div().flex().flex_col().gap(px(theme.metrics.spacing_3))
}

// ---- Easing ---------------------------------------------------------------

fn easing_demo(_window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme().clone();
    let curves: [(&'static str, Box<dyn Fn(f32) -> f32>); 5] = [
        ("ease_out_cubic", Box::new(ease_out_cubic)),
        ("ease_in_out_cubic", Box::new(ease_in_out_cubic)),
        ("ease_out_expo", Box::new(ease_out_expo)),
        ("smoothstep", Box::new(smoothstep)),
        (
            "cubic-bezier(.25,.1,.25,1)",
            Box::new(|t| CubicBezier::EASE.ease(t)),
        ),
    ];
    let plots = curves.into_iter().map(|(name, f)| {
        let bars = (0..PLOT_STEPS).map(|i| {
            let v = f(i as f32 / (PLOT_STEPS - 1) as f32);
            div()
                .w(px(theme.metrics.spacing_2))
                .h(px(PLOT_HEIGHT * v.clamp(0.0, 1.0)))
                .bg(theme.accent)
        });
        let long = name.len() > 20;
        column(&theme)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_end()
                    .gap(px(theme.metrics.spacing_1))
                    .h(px(PLOT_HEIGHT))
                    .children(bars),
            )
            .child(
                div()
                    .max_w(px(if long { BOX } else { PLOT_HEIGHT * 2.0 }))
                    .text_size(px(theme.metrics.font_size_xs))
                    .text_color(theme.text_secondary)
                    .child(SharedString::from(name)),
            )
    });
    column(&theme)
        .child(Note::new("gallery-motion-easing-note"))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(theme.metrics.spacing_4))
                .children(plots),
        )
        .into_any_element()
}

// ---- HoverFade --------------------------------------------------------------

struct HoverDemo {
    fade: HoverFade,
    clock: FrameClock,
}

impl HoverDemo {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            fade: HoverFade::new(cx.theme().metrics.motion.hover_ms),
            clock: FrameClock::new(),
        }
    }
}

impl Render for HoverDemo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let (dt, settings) = tick(&mut self.clock, cx);
        self.fade.advance(dt, &settings);
        self.fade.request_frame(window);
        let target = |id: &'static str, text: &'static str| {
            stage_box(&theme)
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .child(Msg::key(text).resolve())
        };
        let hover_box = target("motion-hover-box", "gallery-motion-hover-me")
            .bg(self.fade.fill(theme.accent))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.fade.set_hovered(*hovered);
                cx.notify();
            }));
        column(&theme)
            .child(Note::new("gallery-motion-hover-note"))
            .child(
                StateRow::new()
                    .state("gallery-motion-state-live", hover_box)
                    .state(
                        "gallery-motion-state-rest",
                        target("motion-hover-rest", "gallery-motion-short"),
                    )
                    .state(
                        "gallery-motion-state-long",
                        target("motion-hover-long", "gallery-motion-long-text")
                            .overflow_hidden()
                            .text_size(px(theme.metrics.font_size_xs)),
                    ),
            )
            .child(readout(&theme, "amount", self.fade.amount()))
    }
}

// ---- Presence ---------------------------------------------------------------

struct PresenceDemo {
    presence: Presence,
    clock: FrameClock,
}

impl PresenceDemo {
    fn new(cx: &mut Context<Self>) -> Self {
        let m = cx.theme().metrics.motion;
        Self {
            presence: Presence::new(true, m.enter_ms, m.exit_ms),
            clock: FrameClock::new(),
        }
    }
}

impl Render for PresenceDemo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let (dt, settings) = tick(&mut self.clock, cx);
        self.presence.advance(dt, &settings);
        self.presence.request_frame(window);
        let shown = self.presence.mounted().then(|| {
            stage_box(&theme)
                .opacity(self.presence.opacity())
                .flex()
                .items_center()
                .justify_center()
                .child(Msg::key("gallery-motion-panel").resolve())
        });
        let toggle = demo_button(&theme, "motion-presence-toggle", "gallery-motion-toggle")
            .on_click(cx.listener(|this, _, _, cx| {
                let next = !matches!(
                    this.presence.phase(),
                    greece::motion::PresencePhase::Present
                        | greece::motion::PresencePhase::Entering
                );
                this.presence.set_present(next);
                cx.notify();
            }));
        column(&theme)
            .child(Note::new("gallery-motion-presence-note"))
            .child(toggle)
            .child(div().h(px(BOX)).children(shown))
            .child(readout(&theme, "opacity", self.presence.opacity()))
    }
}

// ---- PressScale -------------------------------------------------------------

struct PressDemo {
    control: PressScale,
    card: PressScale,
    clock: FrameClock,
}

impl PressDemo {
    fn new(cx: &mut Context<Self>) -> Self {
        let ms = cx.theme().metrics.motion.press_ms;
        Self {
            control: PressScale::new(PressStrength::Control, ms),
            card: PressScale::new(PressStrength::Card, ms),
            clock: FrameClock::new(),
        }
    }
}

impl Render for PressDemo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let (dt, settings) = tick(&mut self.clock, cx);
        for p in [&mut self.control, &mut self.card] {
            p.advance(dt, &settings);
            p.request_frame(window);
        }
        let control = self.control.apply(
            stage_box(&theme)
                .id("motion-press-control")
                .flex()
                .items_center()
                .justify_center()
                .child(Msg::key("gallery-motion-control").resolve()),
            BOX,
            BOX,
        );
        let card = self.card.apply(
            stage_box(&theme)
                .id("motion-press-card")
                .flex()
                .items_center()
                .justify_center()
                .child(Msg::key("gallery-motion-card").resolve()),
            BOX,
            BOX,
        );
        // Release on mouse-up anywhere in the page is not available per element,
        // so each box also releases when the pointer leaves it.
        let control = control
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|t, _, _, cx| {
                    t.control.set_pressed(true);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|t, _, _, cx| {
                    t.control.set_pressed(false);
                    cx.notify();
                }),
            )
            .on_hover(cx.listener(|t, h: &bool, _, cx| {
                if !*h {
                    t.control.set_pressed(false);
                    cx.notify();
                }
            }));
        let card = card
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|t, _, _, cx| {
                    t.card.set_pressed(true);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|t, _, _, cx| {
                    t.card.set_pressed(false);
                    cx.notify();
                }),
            )
            .on_hover(cx.listener(|t, h: &bool, _, cx| {
                if !*h {
                    t.card.set_pressed(false);
                    cx.notify();
                }
            }));
        column(&theme)
            .child(Note::new("gallery-motion-press-note"))
            .child(
                StateRow::new()
                    .state(
                        "gallery-motion-state-control",
                        div().w(px(BOX)).h(px(BOX)).child(control),
                    )
                    .state(
                        "gallery-motion-state-card",
                        div().w(px(BOX)).h(px(BOX)).child(card),
                    ),
            )
            .child(readout(&theme, "control", self.control.scale()))
            .child(readout(&theme, "card", self.card.scale()))
    }
}

// ---- Flight -----------------------------------------------------------------

struct FlightDemo {
    flight: Flight,
    right: bool,
    clock: FrameClock,
}

/// Where the flying box rests on each side of its track.
fn flight_rect(right: bool) -> FlightRect {
    if right {
        FlightRect::new(200.0, 40.0, BOX * 1.5, BOX / 2.0)
    } else {
        FlightRect::new(0.0, 0.0, BOX, BOX)
    }
}

impl FlightDemo {
    fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            flight: Flight::new(flight_rect(false)),
            right: false,
            clock: FrameClock::new(),
        }
    }
}

impl Render for FlightDemo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let (dt, settings) = tick(&mut self.clock, cx);
        self.flight.advance(dt, &settings);
        self.flight.request_frame(window);
        let r = self.flight.rect();
        let toggle = demo_button(&theme, "motion-flight-toggle", "gallery-motion-toggle").on_click(
            cx.listener(|this, _, _, cx| {
                this.right = !this.right;
                this.flight.fly_to(flight_rect(this.right));
                cx.notify();
            }),
        );
        column(&theme)
            .child(Note::new("gallery-motion-flight-note"))
            .child(toggle)
            .child(
                div().relative().h(px(BOX + 16.0)).w_full().child(
                    stage_box(&theme)
                        .absolute()
                        .left(px(r.x))
                        .top(px(r.y))
                        .w(px(r.width))
                        .h(px(r.height))
                        .bg(theme.accent),
                ),
            )
            .child(readout(&theme, "x", r.x))
    }
}

// ---- Cascade ----------------------------------------------------------------

struct CascadeDemo {
    cascade: Cascade,
    clock: FrameClock,
}

const CASCADE_ROWS: usize = 6;

impl CascadeDemo {
    fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            cascade: Cascade::new(CASCADE_ROWS),
            clock: FrameClock::new(),
        }
    }
}

impl Render for CascadeDemo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let (dt, settings) = tick(&mut self.clock, cx);
        self.cascade.advance(dt, &settings);
        self.cascade.request_frame(window);
        let rows = (0..CASCADE_ROWS).map(|i| {
            div()
                .mt(px(self.cascade.offset(i)))
                .opacity(self.cascade.opacity(i))
                .px(px(theme.metrics.spacing_3))
                .py(px(theme.metrics.spacing_1))
                .bg(theme.surface)
                .border(px(theme.metrics.border_width))
                .border_color(theme.border)
                .rounded(px(theme.metrics.radius_sm))
                .text_color(theme.text_primary)
                .child(
                    Msg::key("gallery-motion-row")
                        .arg("index", i as i64 + 1)
                        .resolve(),
                )
        });
        let replay = demo_button(&theme, "motion-cascade-replay", "gallery-motion-replay")
            .on_click(cx.listener(|this, _, _, cx| {
                this.cascade.restart(CASCADE_ROWS);
                cx.notify();
            }));
        column(&theme)
            .child(Note::new("gallery-motion-cascade-note"))
            .child(replay)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(theme.metrics.spacing_1))
                    .children(rows),
            )
            .child(readout(&theme, "row 1", self.cascade.progress(0)))
    }
}

// ---- Springs ----------------------------------------------------------------

struct SpringsDemo {
    snappy: greece::motion::Settling,
    gentle: greece::motion::Settling,
    on: bool,
    clock: FrameClock,
}

impl SpringsDemo {
    fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            snappy: Springs::snappy(0.0),
            gentle: Springs::gentle(0.0),
            on: false,
            clock: FrameClock::new(),
        }
    }
}

impl Render for SpringsDemo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let (dt, settings) = tick(&mut self.clock, cx);
        for s in [&mut self.snappy, &mut self.gentle] {
            s.advance(dt, &settings);
            s.request_frame(window);
        }
        let bar = |value: f32| {
            div()
                .h(px(theme.metrics.spacing_3))
                .w(px(BOX * 3.0))
                .bg(theme.surface)
                .child(
                    div()
                        .h_full()
                        .w(px(BOX * 3.0 * value.clamp(0.0, 1.0)))
                        .bg(theme.accent),
                )
        };
        let toggle = demo_button(&theme, "motion-springs-toggle", "gallery-motion-toggle")
            .on_click(cx.listener(|this, _, _, cx| {
                this.on = !this.on;
                let target = if this.on { 1.0 } else { 0.0 };
                this.snappy.set_target(target);
                this.gentle.set_target(target);
                cx.notify();
            }));
        column(&theme)
            .child(Note::new("gallery-motion-springs-note"))
            .child(toggle)
            .child(bar(self.snappy.value()))
            .child(readout(&theme, "snappy", self.snappy.value()))
            .child(bar(self.gentle.value()))
            .child(readout(&theme, "gentle", self.gentle.value()))
    }
}
