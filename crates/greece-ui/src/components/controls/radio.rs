//! A ring and dot radio button and its group.
//!
//! Responsibility: [`Radio`] draws the ring and dot; [`RadioGroup`]
//! owns the one-of-many rule (which radio is the tab stop, arrow-key
//! movement). The row, label, states and wiring come from the shared `Toggle`.
//!
//! Layer: sits on whatever surface holds it. States: default, hover, pressed,
//! focus-visible, disabled, selected.
//!
//! Keyboard (WAI-ARIA radio group): Tab enters the group on the selected radio
//! (or the first enabled one). Down and Right select the next enabled radio,
//! Up and Left the previous one, wrapping at the ends. Space selects the
//! focused radio. Disabled radios are skipped.
//!
//! ```ignore
//! RadioGroup::new("size", Some(selected))
//!     .label("greece-demo-size")
//!     .option("greece-demo-small")
//!     .option("greece-demo-large")
//!     .on_change(|index, _window, cx| { /* store `index` */ });
//! ```

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    App, ElementId, FocusHandle, KeyDownEvent, Role, StyleRefinement, Window, div, px,
    transparent_black,
};

use super::toggle::Toggle;
use crate::Block;
use crate::blocks::levels::TabStop;
use crate::blocks::prelude::*;
use crate::components::style::StateStyle;
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// The dot is this share of the ring's diameter. A ratio, so it scales with the ring.
const DOT_RATIO: f32 = 0.5;

/// A controlled radio button. Use [`RadioGroup`] for the one-of-many rule.
///
/// Clicking an unselected radio calls `on_select`. Clicking a selected one does nothing.
#[derive(IntoElement, Block)]
#[block(level = Control, via = toggle)]
pub struct Radio {
    selected: bool,
    toggle: Toggle,
}

impl Radio {
    /// Creates a radio with a stable id and controlled selected state.
    pub fn new(id: impl Into<ElementId>, selected: bool) -> Self {
        Self {
            selected,
            toggle: Toggle::new(id, Role::RadioButton, selected),
        }
    }

    /// Sets a visible and accessible label. A `&'static str` is an i18n key.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.toggle = self.toggle.label(label);
        self
    }

    /// Announces the radio as item `position` of `size` (both 1-based).
    pub fn in_set(mut self, position: usize, size: usize) -> Self {
        self.toggle = self.toggle.position_in_set(position, size);
        self
    }

    /// Called when the user picks this radio while it is not selected.
    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.toggle = self.toggle.on_change(move |next, window, cx| {
            if next {
                handler(window, cx);
            }
        });
        self
    }
}

impl RenderOnce for Radio {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let selected = self.selected;
        let ring = metrics.font_size_lg;
        let ring_style = StateStyle::new()
            .default(
                StyleRefinement::default()
                    .size(px(ring))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(metrics.radius_full))
                    .border(px(metrics.border_width))
                    .border_color(if selected { theme.accent } else { theme.border })
                    .bg(theme.surface),
            )
            .hover(StyleRefinement::default().border_color(theme.border_hover))
            .pressed(StyleRefinement::default().bg(theme.surface_active))
            .disabled(
                StyleRefinement::default()
                    .bg(theme.surface_hover)
                    .border_color(theme.border),
            );
        self.toggle.render(
            "radio-ring",
            ring_style,
            move |mark, theme, disabled| {
                if !selected {
                    return mark;
                }
                mark.child(
                    div()
                        .size(px(ring * DOT_RATIO))
                        .rounded(px(theme.metrics.radius_full))
                        .bg(if disabled {
                            theme.text_disabled
                        } else {
                            theme.accent
                        }),
                )
            },
            window,
            cx,
        )
    }
}

/// Callback that receives the index of the newly chosen option.
type OnPick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// One option of a [`RadioGroup`].
struct RadioOption {
    label: Msg,
    disabled: bool,
}

/// A controlled group of radios, of which at most one is selected.
#[derive(IntoElement, Block)]
#[block(level = Control)]
pub struct RadioGroup {
    base: ControlData,
    selected: Option<usize>,
    options: Vec<RadioOption>,
    horizontal: bool,
    on_change: Option<OnPick>,
}

impl RadioGroup {
    /// Creates an empty group. `selected` is the index of the chosen option.
    pub fn new(id: impl Into<ElementId>, selected: Option<usize>) -> Self {
        // The group is a container, not a tab stop: no ring, no focus of its own.
        let mut base = ControlData::new(id, Role::RadioGroup);
        base.ring = false;
        base.tab_stop = TabStop::Skip;
        base.frame.shape = Shape::new(Radius::None, Border::None);
        Self {
            base,
            selected,
            options: Vec::new(),
            horizontal: false,
            on_change: None,
        }
    }

    /// Adds an option. A `&'static str` is an i18n key.
    pub fn option(mut self, label: impl Into<Msg>) -> Self {
        self.options.push(RadioOption {
            label: label.into(),
            disabled: false,
        });
        self
    }

    /// Adds an option that cannot be chosen.
    pub fn disabled_option(mut self, label: impl Into<Msg>) -> Self {
        self.options.push(RadioOption {
            label: label.into(),
            disabled: true,
        });
        self
    }

    /// Names the group for assistive technology. Defaults to the id.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.base.name = Some(label.into());
        self
    }

    /// Lays the options out in a row instead of a column.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    /// Reports the index of the option the user chose.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// The index that receives Tab: the selected option if enabled, else the first enabled.
fn tab_stop_index(selected: Option<usize>, enabled: &[bool]) -> Option<usize> {
    selected
        .filter(|&i| enabled.get(i).copied().unwrap_or(false))
        .or_else(|| enabled.iter().position(|&e| e))
}

/// The next enabled index after `from`, wrapping, or `None` when no other is enabled.
fn step_enabled(enabled: &[bool], from: usize, forward: bool) -> Option<usize> {
    let n = enabled.len();
    (1..n)
        .map(|k| {
            if forward {
                (from + k) % n
            } else {
                (from + n - k) % n
            }
        })
        .find(|&i| enabled[i])
}

/// `Some(true)` for the keys that move forward, `Some(false)` backward.
fn key_direction(key: &str) -> Option<bool> {
    match key {
        "down" | "right" => Some(true),
        "up" | "left" => Some(false),
        _ => None,
    }
}

impl RadioGroup {
    /// One focus handle per option, kept between frames.
    fn focus_handles(&self, window: &mut Window, cx: &mut App) -> Rc<Vec<FocusHandle>> {
        Rc::new(
            (0..self.options.len())
                .map(|i| {
                    window
                        .use_keyed_state(
                            (self.base.id.clone(), format!("focus-{i}")),
                            cx,
                            |_, cx| cx.focus_handle(),
                        )
                        .read(cx)
                        .clone()
                })
                .collect(),
        )
    }
}

impl RenderOnce for RadioGroup {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let spacing = cx.theme().metrics.spacing_2;
        let count = self.options.len();
        let enabled: Rc<Vec<bool>> = Rc::new(
            self.options
                .iter()
                .map(|o| !(o.disabled || self.base.disabled))
                .collect(),
        );
        let handles = self.focus_handles(window, cx);
        let stop = tab_stop_index(self.selected, &enabled);
        for (i, handle) in handles.iter().enumerate() {
            // Roving tab stop: only one radio is reachable with Tab.
            handle.clone().tab_stop(Some(i) == stop);
        }

        debug_assert!(
            self.base.name.is_some(),
            "radio group `{}` has no spoken name",
            self.base.id
        );
        let group_id = self.base.id.clone();
        // `Layer::Page` paints a fill; the group sits on its parent, so clear it.
        // REQUEST: a `Layer::None` in `visual/layer.rs`, then drop this override.
        let mut root = self
            .base
            .wire(
                div().flex().gap(px(spacing)).map(|d| {
                    if self.horizontal {
                        d.flex_row()
                    } else {
                        d.flex_col()
                    }
                }),
                window,
                cx,
            )
            .bg(transparent_black());

        if let Some(on_change) = self.on_change.clone() {
            let (selected, enabled, handles) = (self.selected, enabled.clone(), handles.clone());
            root = root.on_key_down(move |event: &KeyDownEvent, window, cx| {
                let Some(forward) = key_direction(&event.keystroke.key) else {
                    return;
                };
                let current = handles
                    .iter()
                    .position(|h| h.is_focused(window))
                    .or(selected)
                    .unwrap_or(0);
                if let Some(next) = step_enabled(&enabled, current, forward) {
                    window.focus(&handles[next], cx);
                    on_change(next, window, cx);
                    cx.stop_propagation();
                }
            });
        }

        let selected = self.selected;
        root.children(self.options.into_iter().enumerate().map(|(i, option)| {
            let mut radio = Radio::new(
                ElementId::NamedChild(Arc::new(group_id.clone()), format!("radio-{i}").into()),
                selected == Some(i),
            )
            .label(option.label)
            .disabled(!enabled[i])
            .in_set(i + 1, count)
            .focus_handle(&handles[i]);
            if let Some(on_change) = self.on_change.clone() {
                radio = radio.on_select(move |window, cx| on_change(i, window, cx));
            }
            radio
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_wraps_and_skips_disabled() {
        let enabled = [true, false, true, true];
        assert_eq!(step_enabled(&enabled, 0, true), Some(2));
        assert_eq!(step_enabled(&enabled, 3, true), Some(0));
        assert_eq!(step_enabled(&enabled, 0, false), Some(3));
        assert_eq!(step_enabled(&enabled, 2, false), Some(0));
    }

    #[test]
    fn step_finds_nothing_when_alone() {
        assert_eq!(step_enabled(&[true], 0, true), None);
        assert_eq!(step_enabled(&[true, false], 0, true), None);
        assert_eq!(step_enabled(&[], 0, true), None);
    }

    #[test]
    fn tab_stop_prefers_selected_enabled() {
        assert_eq!(tab_stop_index(Some(2), &[true, true, true]), Some(2));
        assert_eq!(tab_stop_index(Some(1), &[true, false, true]), Some(0));
        assert_eq!(tab_stop_index(None, &[false, true]), Some(1));
        assert_eq!(tab_stop_index(None, &[false]), None);
    }

    #[test]
    fn arrow_keys_map_to_directions() {
        assert_eq!(key_direction("down"), Some(true));
        assert_eq!(key_direction("right"), Some(true));
        assert_eq!(key_direction("up"), Some(false));
        assert_eq!(key_direction("left"), Some(false));
        assert_eq!(key_direction("a"), None);
    }
}
