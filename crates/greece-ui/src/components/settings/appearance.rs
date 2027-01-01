//! Appearance settings: a plain value and a panel that edits it.
//!
//! Single responsibility: describe the user's look-and-feel choices
//! ([`AppearanceSettings`]) and let the user edit them
//! ([`AppearanceSettingsPanel`]). The panel is controlled: it shows the value
//! it is given and reports the next one through `on_change`. It never touches
//! the theme; the application decides when to call
//! [`AppearanceSettings::apply`] and whether to store the value.
//!
//! Keyboard: Tab moves between rows. Arrows operate tabs and sliders; Space
//! toggles a switch or presses a button.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, ElementId, Role, Window, WindowAppearance, div, px};

use crate::components::controls::{Button, Slider, Switch};
use crate::components::structure::{OptionCard, Tab, TabBar};
use crate::motion::{MotionPace, ReduceMotion, set_motion_pace, set_reduce_motion};
use crate::msg::Msg;
use crate::theme::{
    MAX_SCALE, MIN_SCALE, Rounding, RowSize, Theme, ThemeContextExt as _, ThemeOverrides, set_theme,
};

/// Smallest window opacity the panel offers.
const MIN_OPACITY: f32 = 0.2;
/// Change of the scale per step.
const SCALE_STEP: f32 = 0.1;

/// Which palette to use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemeChoice {
    /// The light palette.
    #[default]
    Light,
    /// The dark palette.
    Dark,
    /// Follow the operating system. Without a reported preference, dark.
    System,
}

impl ThemeChoice {
    const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::System];

    fn key(self) -> &'static str {
        match self {
            Self::Light => "greece-settings-theme-light",
            Self::Dark => "greece-settings-theme-dark",
            Self::System => "greece-settings-theme-system",
        }
    }
}

/// The user's appearance choices. It has no persistence: the application
/// stores and restores it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppearanceSettings {
    /// The palette.
    pub theme: ThemeChoice,
    /// Interface scale, 0.5 to 2.0.
    pub scale: f32,
    /// Corner rounding.
    pub rounding: Rounding,
    /// Row density.
    pub row_size: RowSize,
    /// Window opacity, 0.2 to 1.0. Only matters for a transparent window.
    pub opacity: f32,
    /// Frosted surfaces on or off.
    pub blur: bool,
    /// Instant animations.
    pub reduce_motion: bool,
    /// Animation speed.
    pub motion_pace: MotionPace,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::Light,
            scale: 1.0,
            rounding: Rounding::default(),
            row_size: RowSize::default(),
            opacity: 1.0,
            blur: true,
            reduce_motion: false,
            motion_pace: MotionPace::default(),
        }
    }
}

impl AppearanceSettings {
    /// Returns the value with every field held inside its range.
    pub fn clamped(mut self) -> Self {
        self.scale = if self.scale.is_finite() {
            self.scale.clamp(MIN_SCALE, MAX_SCALE)
        } else {
            1.0
        };
        self.opacity = if self.opacity.is_finite() {
            self.opacity.clamp(MIN_OPACITY, 1.0)
        } else {
            1.0
        };
        self
    }

    /// Builds the theme these settings describe, on top of `current` (so the
    /// window's own `transparent` flag is kept).
    pub fn theme_for(&self, current: &Theme, appearance: WindowAppearance) -> Theme {
        let me = self.clamped();
        let dark = match me.theme {
            ThemeChoice::Light => false,
            ThemeChoice::Dark => true,
            ThemeChoice::System => !matches!(
                appearance,
                WindowAppearance::Light | WindowAppearance::VibrantLight
            ),
        };
        let base = if dark { Theme::dark() } else { Theme::light() };
        let metrics = current
            .metrics
            .with_scale(me.scale)
            .with_rounding(me.rounding)
            .with_row_size(me.row_size);
        let mut theme = base.with_overrides(&ThemeOverrides {
            metrics: Some(metrics),
            opacity: Some(me.opacity),
            blur: Some(me.blur),
            ..ThemeOverrides::new()
        });
        theme.transparent = current.transparent;
        theme
    }

    /// Installs the theme with the cross-fade and sets the motion preferences.
    /// Calling it again with the same value changes nothing visible.
    pub fn apply(&self, cx: &mut App) {
        let me = self.clamped();
        let theme = me.theme_for(cx.theme(), cx.window_appearance());
        set_theme(theme, cx);
        set_motion_pace(cx, me.motion_pace);
        set_reduce_motion(
            cx,
            if me.reduce_motion {
                ReduceMotion::Reduce
            } else {
                ReduceMotion::NoPreference
            },
        );
    }
}

type Change = Rc<dyn Fn(AppearanceSettings, &mut Window, &mut App)>;

/// A labeled editor for [`AppearanceSettings`].
#[derive(IntoElement)]
pub struct AppearanceSettingsPanel {
    id: ElementId,
    value: AppearanceSettings,
    on_change: Option<Change>,
}

impl AppearanceSettingsPanel {
    /// Creates a panel with a stable id and the current settings.
    pub fn new(id: impl Into<ElementId>, value: AppearanceSettings) -> Self {
        Self {
            id: id.into(),
            value: value.clamped(),
            on_change: None,
        }
    }

    /// Reports the next settings whenever the user edits one.
    pub fn on_change(
        mut self,
        handler: impl Fn(AppearanceSettings, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// One labeled row: a group named by `label`, holding `control`.
fn row(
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

fn child(id: &ElementId, name: &'static str) -> ElementId {
    ElementId::NamedChild(std::sync::Arc::new(id.clone()), name.into())
}

impl RenderOnce for AppearanceSettingsPanel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let v = self.value;
        let id = self.id;
        let change = self.on_change;
        let transparent = cx.theme().transparent;
        let spacing = cx.theme().metrics.spacing_3;

        let theme_row = {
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

        let scale_row = {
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

        let rounding_row = {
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

        let sizes = [RowSize::Compact, RowSize::Regular, RowSize::Spacious];
        let size_row = {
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

        let opacity_row = {
            let change = change.clone();
            Slider::new(child(&id, "opacity"), v.opacity)
                .label("greece-settings-opacity")
                .range(MIN_OPACITY, 1.0)
                .step(0.05)
                .disabled(!transparent)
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

        let blur_row = {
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

        let reduce_row = {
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

        let paces = [MotionPace::Slow, MotionPace::Default, MotionPace::Fast];
        let pace_row = {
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

        let label = |key: &'static str| Msg::key(key);
        let hint = (!transparent).then(|| label("greece-settings-opacity-hint"));
        div()
            .id(id.clone())
            .role(Role::Group)
            .aria_label(Msg::key("greece-settings-appearance").resolve())
            .flex()
            .flex_col()
            .gap(px(spacing))
            .child(row(
                &id,
                "row-theme",
                label("greece-settings-theme"),
                theme_row,
                None,
                cx,
            ))
            .child(row(
                &id,
                "row-scale",
                label("greece-settings-scale"),
                scale_row,
                None,
                cx,
            ))
            .child(row(
                &id,
                "row-rounding",
                label("greece-settings-rounding"),
                rounding_row,
                None,
                cx,
            ))
            .child(row(
                &id,
                "row-row-size",
                label("greece-settings-row-size"),
                size_row,
                None,
                cx,
            ))
            .child(row(
                &id,
                "row-opacity",
                label("greece-settings-opacity"),
                opacity_row,
                hint,
                cx,
            ))
            .child(row(
                &id,
                "row-blur",
                label("greece-settings-blur"),
                blur_row,
                None,
                cx,
            ))
            .child(row(
                &id,
                "row-reduce",
                label("greece-settings-reduce-motion"),
                reduce_row,
                None,
                cx,
            ))
            .child(row(
                &id,
                "row-pace",
                label("greece-settings-motion-pace"),
                pace_row,
                None,
                cx,
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamped_holds_ranges_and_repairs_nan() {
        let s = AppearanceSettings {
            scale: 9.0,
            opacity: f32::NAN,
            ..Default::default()
        }
        .clamped();
        assert_eq!(s.scale, MAX_SCALE);
        assert_eq!(s.opacity, 1.0);
        let s = AppearanceSettings {
            scale: 0.0,
            opacity: 0.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!((s.scale, s.opacity), (MIN_SCALE, MIN_OPACITY));
    }

    #[test]
    fn theme_for_maps_every_field() {
        let s = AppearanceSettings {
            theme: ThemeChoice::System,
            scale: 1.5,
            rounding: Rounding::Square,
            row_size: RowSize::Compact,
            opacity: 0.5,
            blur: false,
            ..Default::default()
        };
        let mut current = Theme::light();
        current.transparent = true;
        let t = s.theme_for(&current, WindowAppearance::Dark);
        assert!(t.is_dark && t.transparent && !t.blur);
        assert_eq!(t.opacity, 0.5);
        assert_eq!(t.metrics.scale, 1.5);
        assert_eq!(t.metrics.rounding, Rounding::Square);
        assert_eq!(t.metrics.row_size, RowSize::Compact);
        assert!(!s.theme_for(&current, WindowAppearance::Light).is_dark);
    }
}
