//! The shared core of `Checkbox`, `Switch` and `Radio`.
//!
//! Responsibility: the row layout (mark plus optional label), the disabled
//! label color, the `on_change` wiring and the state layers of a two-state
//! control. Each public component supplies only its mark and its role.
//!
//! Level: `Chosen` (design 9.7, D3). Identity, name, focus and the focus ring
//! come from `ControlData::wire`; the state attribute (`aria_toggled`, picked
//! by the role), position in set, click and tooltip come from `ChosenData::root`.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, App, Div, ElementId, Role, Stateful, Window, div, px};

use crate::Block;
use crate::blocks::prelude::*;
use crate::components::style::{StateStyle, apply_state_style};
use crate::msg::Msg;
use crate::theme::{Intent, Theme, ThemeContextExt as _};

/// State and wiring shared by two-state controls.
#[derive(Block)]
#[block(level = Chosen)]
pub(super) struct Toggle {
    base: ChosenData,
    label: Option<Msg>,
}

impl Toggle {
    pub(super) fn new(id: impl Into<ElementId>, role: Role, on: bool) -> Self {
        let mut control = ControlData::new(id, role);
        control.frame.layer = Layer::Clear;
        control.frame.shape = Shape::new(Radius::Sm, Border::None);
        let mut base = ChosenData::new(control);
        base.mark.state = on.into();
        Self { base, label: None }
    }

    pub(super) fn id(&self) -> &ElementId {
        &self.base.press.control.id
    }

    /// How far the State channel has moved: `0.0` off, `1.0` on.
    ///
    /// Uses this control's own transitions, so a caller `.still()` or `.transition(State, ..)`
    /// reaches the mark. With reduced motion, a theme with motion off or no State
    /// transition there is no channel and the value is the target at once.
    pub(super) fn state_amount(&self, on: bool, window: &mut Window, cx: &mut App) -> f32 {
        let target = f32::from(u8::from(on));
        let scope = Scope::new(self.id());
        let rest = move |intent| if intent == Intent::State { target } else { 0.0 };
        let transitions = &self.base.press.control.frame.transitions;
        let Some(animator) = Animator::get(&scope, transitions, rest, window, cx) else {
            return target;
        };
        animator.update(cx, |a, cx| {
            if !a.drives(Intent::State) {
                return target;
            }
            a.set(Intent::State, target);
            a.tick(window, cx);
            a.amount(Intent::State)
        })
    }

    pub(super) fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Marks the control as partly on (a checkbox with some children checked).
    pub(super) fn mixed(mut self, mixed: bool) -> Self {
        if mixed {
            self.base.mark.state = Tri::Mixed;
        }
        self
    }

    /// Announces the control as item `position` of `size` (both 1-based).
    pub(super) fn position_in_set(mut self, position: usize, size: usize) -> Self {
        self.base.position = Some((position, size));
        self
    }

    pub(super) fn on_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.base.on_change = Some(Rc::new(move |next, window, cx| {
            handler(next == Tri::On, window, cx)
        }));
        self
    }

    /// Builds the row. `mark_style` is the component's own layers, overlaid
    /// with the caller's style; `fill_mark` adds the mark's children and learns whether the control is disabled.
    /// The row reserves a transparent ring border that turns `focus_ring` on keyboard focus.
    pub(super) fn render(
        mut self,
        mark_name: &'static str,
        mark_style: StateStyle,
        fill_mark: impl FnOnce(Stateful<Div>, &Theme, bool) -> Stateful<Div>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let control = &mut self.base.press.control;
        let disabled = control.disabled;
        let visible = self.label.as_ref().map(Msg::resolve);
        if control.name.is_none() {
            control.name = self.label.clone();
        }
        let mark_id = control.child_id(mark_name);
        let state_style = mark_style.overlay(&control.states);
        let theme = cx.theme();
        let metrics = &theme.metrics;

        // The mark keeps its size however long the label is.
        let mark = fill_mark(
            apply_state_style(div().id(mark_id), &state_style, disabled),
            theme,
            disabled,
        )
        .flex_none();
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_2))
            .cursor_pointer()
            .child(mark);
        if let Some(label) = visible {
            // `min_w_0` lets the label shrink below its text width, so a long
            // label wraps inside the row instead of spilling past it.
            row = row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(if disabled {
                        theme.text_disabled
                    } else {
                        theme.text_primary
                    })
                    .text_size(px(metrics.font_size_md))
                    .child(label),
            );
        }
        self.base.root(row, window, cx)
    }
}
