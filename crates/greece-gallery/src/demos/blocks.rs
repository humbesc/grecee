//! "Blocks and motion" page (design 9.10): one live example per block level,
//! one per motion intent, and a switch between the `standard`, `sober` and
//! `off` motion themes. Texts are literals: this is a developer page.
//! Keyboard: every control is a normal tab stop; Left/Right move inside the
//! radio group and the tab strip.

use crate::state::keyed_state;
use std::time::Instant;

use greece::gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use greece::motion::{FrameClock, Smooth};
use greece::ui::set_theme;
use greece::ui::theme::MotionTheme;
use greece::{
    Button, ButtonVariant, Card, Checkbox, Msg, OptionCard, RadioGroup, Skeleton, Switch, Tab,
    Tabs, TextInput, ThemeContextExt as _, Tooltip,
};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, StateRow};

/// Width of the layout-spring box when closed and open, in logical pixels.
const NARROW: f32 = 80.0;
const WIDE: f32 = 260.0;

/// The catalogue entries of this page.
pub fn entries() -> Vec<Entry> {
    vec![Entry {
        name: "Blocks and motion",
        group: Group::Motion,
        status: Status::Done,
        agent: 0,
        demo: |window, cx| {
            keyed_state(window, "blocks-page", cx, |_, _| Page::new()).into_any_element()
        },
    }]
}

fn lit(text: &'static str) -> Msg {
    Msg::literal(text)
}

struct Page {
    /// 0 standard, 1 sober, 2 off.
    mode: usize,
    checked: bool,
    on: bool,
    chosen: usize,
    option: bool,
    tab: usize,
    text: String,
    wide: bool,
    width: Smooth,
    clock: FrameClock,
}

impl Page {
    fn new() -> Self {
        Self {
            mode: 0,
            checked: true,
            on: false,
            chosen: 0,
            option: false,
            tab: 0,
            text: "Ada".into(),
            wide: false,
            width: Smooth::width(NARROW),
            clock: FrameClock::new(),
        }
    }
}

fn theme_for(mode: usize) -> MotionTheme {
    match mode {
        0 => MotionTheme::standard(),
        1 => MotionTheme::sober(),
        _ => MotionTheme::off(),
    }
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let spacing = cx.theme().metrics.spacing_3;

        // Layout spring: only the standard theme springs (layout is a curve in sober).
        let dt = self.clock.tick(Instant::now());
        let target = if self.wide { WIDE } else { NARROW };
        self.width.set_target(target);
        if cx.theme().motion.enabled
            && matches!(
                cx.theme().motion.layout,
                greece::ui::theme::Motion::Spring(_)
            )
        {
            self.width.follow_in(window, dt);
        } else {
            self.width.spring.value = target;
        }

        let switcher = {
            let this = this.clone();
            RadioGroup::new("blocks-mode", Some(self.mode))
                .label(lit("Motion theme"))
                .option(lit("standard"))
                .option(lit("sober"))
                .option(lit("off"))
                .on_change(move |i, _, cx| {
                    this.update(cx, |p, cx| {
                        p.mode = i;
                        cx.notify();
                    });
                    let mut theme = cx.theme().clone();
                    theme.motion = theme_for(i);
                    set_theme(theme, cx);
                })
        };

        let levels = StateRow::new()
            .state(
                lit("Frame"),
                Card::new("blocks-frame")
                    .title(lit("Card"))
                    .description(lit("Frame: paint only")),
            )
            .state(lit("Control"), {
                let this = this.clone();
                Checkbox::new("blocks-check", self.checked)
                    .label(lit("Checkbox"))
                    .on_change(move |v, _, cx| {
                        this.update(cx, |p, cx| {
                            p.checked = v;
                            cx.notify();
                        })
                    })
            })
            .state(
                lit("Pressable"),
                Button::new("blocks-button", lit("Button")).variant(ButtonVariant::Primary),
            )
            .state(lit("Chosen"), {
                let this = this.clone();
                OptionCard::new("blocks-option", lit("Option"), self.option)
                    .description(lit("Chosen: mark + ring"))
                    .on_select(move |_, cx| {
                        this.update(cx, |p, cx| {
                            p.option = !p.option;
                            cx.notify();
                        })
                    })
            })
            .state(lit("Row"), {
                let this = this.clone();
                Tabs::new("blocks-row")
                    .tab(Tab::new("a", lit("One")))
                    .tab(Tab::new("b", lit("Two")))
                    .selected(self.tab)
                    .on_change(move |i, _, cx| {
                        this.update(cx, |p, cx| {
                            p.tab = i;
                            cx.notify();
                        })
                    })
            })
            .state(lit("FieldBox"), {
                let this = this.clone();
                TextInput::new("blocks-field", self.text.clone())
                    .label(lit("Name"))
                    .on_change(move |v, _, cx| {
                        this.update(cx, |p, cx| {
                            p.text = v;
                            cx.notify();
                        })
                    })
            })
            .state(
                lit("Overlay"),
                Tooltip::with_id("blocks-tip", lit("An overlay enters and exits"))
                    .child(Button::new("blocks-tip-trigger", lit("Hover for tooltip"))),
            );

        let intents = StateRow::new()
            .state(
                lit("Hover"),
                Button::new("blocks-hover", lit("Move over me")).variant(ButtonVariant::Secondary),
            )
            .state(
                lit("Press"),
                Button::new("blocks-press", lit("Press and hold")).variant(ButtonVariant::Primary),
            )
            .state(lit("State"), {
                let this = this.clone();
                Switch::new("blocks-switch", self.on)
                    .label(lit("Switch thumb"))
                    .on_change(move |v, _, cx| {
                        this.update(cx, |p, cx| {
                            p.on = v;
                            cx.notify();
                        })
                    })
            })
            .state(
                lit("Enter / exit"),
                Tooltip::with_id("blocks-tip2", lit("Fades in, fades out"))
                    .child(Button::new("blocks-tip2-trigger", lit("Hover, then leave"))),
            )
            .state(lit("Content swap"), {
                let this = this.clone();
                Tabs::new("blocks-swap")
                    .tab(Tab::new("x", lit("First")))
                    .tab(Tab::new("y", lit("Second")))
                    .selected(self.tab)
                    .on_change(move |i, _, cx| {
                        this.update(cx, |p, cx| {
                            p.tab = i;
                            cx.notify();
                        })
                    })
                    .content(|key, _, _| {
                        div()
                            .child(Msg::literal(format!("Panel {key:?}")).resolve())
                            .into_any_element()
                    })
            })
            .state(lit("Layout spring"), {
                let this = this.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        Button::new("blocks-width", lit("Resize")).on_click(move |_, _, cx| {
                            this.update(cx, |p, cx| {
                                p.wide = !p.wide;
                                cx.notify();
                            })
                        }),
                    )
                    .child(
                        div()
                            .h(px(24.0))
                            .w(self.width.pixels())
                            .rounded(px(6.0))
                            .bg(cx.theme().accent),
                    )
            })
            .state(
                lit("Ambient loop"),
                div().w(px(160.0)).child(Skeleton::new("blocks-skeleton")),
            );

        DemoFrame::new("Blocks and motion", Status::Done)
            .child(Note::new(lit("Switch the motion theme, then try each example. Sober has no springs, press scale or loop. Off lands at once.")))
            .child(div().flex().flex_col().gap(px(spacing)).child(switcher))
            .child(div().child(Msg::literal("Levels").resolve()))
            .child(levels)
            .child(div().child(Msg::literal("Motion intents").resolve()))
            .child(intents)
    }
}

#[allow(dead_code)]
fn _unused(_: AnyElement, _: &App) {}
