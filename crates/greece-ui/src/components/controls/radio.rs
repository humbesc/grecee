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
//! focused radio. Disabled radios are skipped. In a right-to-left locale Left and
//! Right swap. Home and End pick the first and last enabled radio.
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
    App, ElementId, FocusHandle, KeyDownEvent, Modifiers, Role, StyleRefinement, Window, div, px,
};


use super::switch::state_amount;
use super::toggle::Toggle;
use crate::Block;
use crate::blocks::behavior::TabStop as RovingStop;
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
#[block(level = Chosen, via = toggle)]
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
        let selected = self.selected;
        let amount = state_amount(self.toggle.id(), selected, window, cx).clamp(0.0, 1.0);
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let ring = metrics.font_size_lg;
        let layer = |on: bool| {
            StyleRefinement::default().border_color(if on { theme.accent } else { theme.border })
        };
        let ring_style = StateStyle::new()
            .default(
                StateStyle::blend(&layer(false), &layer(true), amount)
                    .size(px(ring))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(metrics.radius_full))
                    .border(px(metrics.border_width))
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
                // The dot grows and shrinks with the State channel.
                if amount <= 0.0 {
                    return mark;
                }
                mark.child(
                    div()
                        .size(px(ring * DOT_RATIO * amount))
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
        base.frame.layer = Layer::Clear;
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
        // Radios wrap at the ends, skip disabled ones, and the choice follows focus.
        let roving = Roving {
            id: ElementId::NamedChild(Arc::new(self.base.id.clone()), "roving".into()),
            len: count,
            axis: Axis::Both,
            mode: RovingMode::Handles,
            edge: Edge::Wrap,
            follow: true,
            typeahead: false,
        };
        let state = roving.state(window, cx);
        // Roving tab stop: only one radio is reachable with Tab. The element
        // registers the handle's own flag, so keep the updated copies.
        let handles: Rc<Vec<FocusHandle>> = Rc::new(
            (0..count)
                .filter_map(|i| {
                    let own = roving.tab_stop(i, self.selected, &enabled) == RovingStop::Own;
                    state.read(cx).handle(i).map(|h| h.clone().tab_stop(own))
                })
                .collect(),
        );

        debug_assert!(
            self.base.name.is_some(),
            "radio group `{}` has no spoken name",
            self.base.id
        );
        let group_id = self.base.id.clone();
        let mut root = self.base.wire(
            div().flex().gap(px(spacing)).map(|d| {
                if self.horizontal {
                    d.flex_row()
                } else {
                    d.flex_col()
                }
            }),
            window,
            cx,
        );

        if let Some(on_change) = self.on_change.clone() {
            let (selected, enabled, handles) = (self.selected, enabled.clone(), handles.clone());
            root = root.on_key_down(move |event: &KeyDownEvent, window, cx| {
                let current = handles
                    .iter()
                    .position(|h| h.is_focused(window))
                    .or(selected)
                    .unwrap_or(0);
                let next = roving.target(
                    &event.keystroke.key,
                    Modifiers::default(),
                    Some(current),
                    &enabled,
                    TextDir::locale(),
                );
                if let Some(next) = next.filter(|&n| n != current) {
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
