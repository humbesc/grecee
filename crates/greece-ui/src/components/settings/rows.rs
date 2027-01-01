//! Row builders for [`super::AppearanceSettingsPanel`].
//!
//! Single responsibility: build one labeled row per setting from the current
//! value. Each row turns an edit into the next [`AppearanceSettings`] and
//! hands it to the panel's change callback; nothing here stores state.
//!
//! Known exception: the scale buttons show the symbols "\u{2212}" and "+" as
//! visible labels. Their accessible labels come from Msg keys.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, ElementId, Role, Window, div, px};

use super::appearance::{AppearanceSettings, MIN_OPACITY, ThemeChoice};
use crate::components::controls::{Button, Slider, Switch};
use crate::components::structure::{OptionCard, Tab, TabBar};
use crate::motion::MotionPace;
use crate::msg::Msg;
use crate::theme::{MAX_SCALE, MIN_SCALE, Rounding, RowSize, ThemeContextExt as _};

/// Change of the scale per step.
const SCALE_STEP: f32 = 0.1;

pub(super) type Change = Rc<dyn Fn(AppearanceSettings, &mut Window, &mut App)>;

/// What every row needs: the panel id, the value and the change callback.
pub(super) struct Rows {
    pub(super) id: ElementId,
    pub(super) v: AppearanceSettings,
    pub(super) change: Option<Change>,
    pub(super) spacing: f32,
    pub(super) transparent: bool,
}

/// One labeled row: a group named by `label`, holding `control`.
pub(super) fn row(
    id: &ElementId,
    name: &'static str,
    label: Msg,
    control: impl IntoElement,
    hint: Option<Msg>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let metrics = &theme.metrics;
    let text = label.resolve();
    let mut group = div()
        .id(ElementId::NamedChild(
            std::sync::Arc::new(id.clone()),
            name.into(),
        ))
        .role(Role::Group)
        .aria_label(text.clone())
        .flex()
        .flex_col()
        .gap(px(metrics.spacing_1))
        .child(
            div()
                .text_size(px(metrics.font_size_sm))
                .text_color(theme.text_secondary)
                .child(text),
        )
        .child(control);
    if let Some(hint) = hint {
        group = group.child(
            div()
                .text_size(px(metrics.font_size_sm))
                .text_color(theme.text_disabled)
                .child(hint.resolve()),
        );
    }
    group
}

pub(super) fn child(id: &ElementId, name: &'static str) -> ElementId {
    ElementId::NamedChild(std::sync::Arc::new(id.clone()), name.into())
}

impl Rows {
    pub(super) fn theme(&self, cx: &App) -> impl IntoElement {
        let (id, v) = (&self.id, self.v);
        let change = &self.change;
        let control = {
        let at = ThemeChoice::ALL
            .iter()
            .position(|t| *t == v.theme)
            .unwrap_or(0);
        let change = change.clone();
        ThemeChoice::ALL
            .iter()
            .fold(TabBar::new(child(&id, "theme-tabs")), |bar, t| {
                bar.tab(Tab::new(t.key(), t.key()))
            })
            .aria_label("greece-settings-theme")
            .selected(at)
            .on_change(move |i, w, cx| {
                if let Some(change) = &change {
                    let mut next = v;
                    next.theme = ThemeChoice::ALL[i.min(2)];
                    change(next, w, cx);
                }
            })
        };
        row(id, "row-theme", Msg::key("greece-settings-theme"), control, None, cx)
    }

    pub(super) fn scale(&self, cx: &App) -> impl IntoElement {
        let (id, v) = (&self.id, self.v);
        let change = &self.change;
        let spacing = self.spacing;
        let control = {
        let step = |delta: f32| {
            let change = change.clone();
            move |_: &gpui::ClickEvent, w: &mut Window, cx: &mut App| {
                if let Some(change) = &change {
                    let mut next = v;
                    next.scale = ((v.scale + delta) * 10.0).round() / 10.0;
                    change(next.clamped(), w, cx);
                }
            }
        };
        let slide = {
            let change = change.clone();
            Slider::new(child(&id, "scale"), v.scale)
                .label("greece-settings-scale")
                .range(MIN_SCALE, MAX_SCALE)
                .step(SCALE_STEP)
                .value_text(|x| {
                    Msg::key("greece-settings-scale-value").arg("percent", f64::from(x * 100.0))
                })
                .on_change(move |x, w, cx| {
                    if let Some(change) = &change {
                        let mut next = v;
                        next.scale = x;
                        change(next.clamped(), w, cx);
                    }
                })
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(spacing))
            .child(
                Button::bare(child(&id, "scale-down"))
                    .label(Msg::literal("\u{2212}"))
                    .aria_label(Msg::key("greece-settings-scale-down").resolve())
                    .disabled(v.scale <= MIN_SCALE)
                    .on_click(step(-SCALE_STEP)),
            )
            .child(div().flex_1().child(slide))
            .child(
                Button::bare(child(&id, "scale-up"))
                    .label(Msg::literal("+"))
                    .aria_label(Msg::key("greece-settings-scale-up").resolve())
                    .disabled(v.scale >= MAX_SCALE)
                    .on_click(step(SCALE_STEP)),
            )
            .child(
                Msg::key("greece-settings-scale-value")
                    .arg("percent", f64::from(v.scale * 100.0))
                    .resolve(),
            )
        };
        row(id, "row-scale", Msg::key("greece-settings-scale"), control, None, cx)
    }

    pub(super) fn rounding(&self, cx: &App) -> impl IntoElement {
        let (id, v) = (&self.id, self.v);
        let change = &self.change;
        let spacing = self.spacing;
        let control = {
        const ALL: [(Rounding, &str, &str); 4] = [
            (
                Rounding::Square,
                "square",
                "greece-settings-rounding-square",
            ),
            (
                Rounding::Subtle,
                "subtle",
                "greece-settings-rounding-subtle",
            ),
            (
                Rounding::Rounded,
                "rounded",
                "greece-settings-rounding-rounded",
            ),
            (Rounding::Round, "round", "greece-settings-rounding-round"),
        ];
        ALL.iter().enumerate().fold(
            div().flex().flex_row().flex_wrap().gap(px(spacing)),
            |cards, (n, (r, name, key))| {
                let change = change.clone();
                let r = *r;
                cards.child(
                    OptionCard::new(child(&id, name), *key, v.rounding == r)
                        .in_set(n + 1, ALL.len())
                        .on_select(move |w, cx| {
                            if let Some(change) = &change {
                                let mut next = v;
                                next.rounding = r;
                                change(next, w, cx);
                            }
                        }),
                )
            },
        )
        };
        row(id, "row-rounding", Msg::key("greece-settings-rounding"), control, None, cx)
    }

    pub(super) fn size(&self, cx: &App) -> impl IntoElement {
        let (id, v) = (&self.id, self.v);
        let change = &self.change;
    let sizes = [RowSize::Compact, RowSize::Regular, RowSize::Spacious];
        let control = {
        let at = sizes.iter().position(|s| *s == v.row_size).unwrap_or(1);
        let change = change.clone();
        TabBar::new(child(&id, "row-size-tabs"))
            .tab(Tab::new("compact", "greece-settings-row-compact"))
            .tab(Tab::new("regular", "greece-settings-row-regular"))
            .tab(Tab::new("spacious", "greece-settings-row-spacious"))
            .aria_label("greece-settings-row-size")
            .selected(at)
            .on_change(move |i, w, cx| {
                if let Some(change) = &change {
                    let mut next = v;
                    next.row_size = sizes[i.min(2)];
                    change(next, w, cx);
                }
            })
        };
        row(id, "row-row-size", Msg::key("greece-settings-row-size"), control, None, cx)
    }

    pub(super) fn opacity(&self, cx: &App) -> impl IntoElement {
        let (id, v) = (&self.id, self.v);
        let change = &self.change;
        let control = {
        let change = change.clone();
        Slider::new(child(&id, "opacity"), v.opacity)
            .label("greece-settings-opacity")
            .range(MIN_OPACITY, 1.0)
            .step(0.05)
            .disabled(!self.transparent)
            .value_text(|x| {
                Msg::key("greece-settings-opacity-value").arg("percent", f64::from(x * 100.0))
            })
            .on_change(move |x, w, cx| {
                if let Some(change) = &change {
                    let mut next = v;
                    next.opacity = x;
                    change(next.clamped(), w, cx);
                }
            })
        };
        row(id, "row-opacity", Msg::key("greece-settings-opacity"), control, (!self.transparent).then(|| Msg::key("greece-settings-opacity-hint")), cx)
    }

    pub(super) fn blur(&self, cx: &App) -> impl IntoElement {
        let (id, v) = (&self.id, self.v);
        let change = &self.change;
        let control = {
        let change = change.clone();
        Switch::new(child(&id, "blur"), v.blur)
            .label("greece-settings-blur")
            .on_change(move |on, w, cx| {
                if let Some(change) = &change {
                    let mut next = v;
                    next.blur = on;
                    change(next, w, cx);
                }
            })
        };
        row(id, "row-blur", Msg::key("greece-settings-blur"), control, None, cx)
    }

    pub(super) fn reduce(&self, cx: &App) -> impl IntoElement {
        let (id, v) = (&self.id, self.v);
        let change = &self.change;
        let control = {
        let change = change.clone();
        Switch::new(child(&id, "reduce-motion"), v.reduce_motion)
            .label("greece-settings-reduce-motion")
            .on_change(move |on, w, cx| {
                if let Some(change) = &change {
                    let mut next = v;
                    next.reduce_motion = on;
                    change(next, w, cx);
                }
            })
        };
        row(id, "row-reduce", Msg::key("greece-settings-reduce-motion"), control, None, cx)
    }

    pub(super) fn pace(&self, cx: &App) -> impl IntoElement {
        let (id, v) = (&self.id, self.v);
        let change = &self.change;
    let paces = [MotionPace::Slow, MotionPace::Default, MotionPace::Fast];
        let control = {
        let at = paces.iter().position(|p| *p == v.motion_pace).unwrap_or(1);
        let change = change.clone();
        TabBar::new(child(&id, "pace-tabs"))
            .tab(Tab::new("slow", "greece-settings-motion-pace-slow"))
            .tab(Tab::new("default", "greece-settings-motion-pace-default"))
            .tab(Tab::new("fast", "greece-settings-motion-pace-fast"))
            .aria_label("greece-settings-motion-pace")
            .selected(at)
            .on_change(move |i, w, cx| {
                if let Some(change) = &change {
                    let mut next = v;
                    next.motion_pace = paces[i.min(2)];
                    change(next, w, cx);
                }
            })
        };
        row(id, "row-pace", Msg::key("greece-settings-motion-pace"), control, None, cx)
    }
}
