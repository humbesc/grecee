//! The shared core of `Checkbox`, `Switch` and `Radio`.
//!
//! Responsibility: the row layout (mark plus optional label), the disabled
//! label color, the `on_change` wiring and the state layers of a two-state
//! control. Each public component supplies only its mark and its role.
//!
//! Level: `Control` (design 9.4). Identity, name, focus and the focus ring
//! come from `ControlData::wire`; the ring is the `focus_ring` token.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Div, ElementId, Role, Stateful, Toggled, Window, div, px, transparent_black};

use crate::Block;
use crate::blocks::prelude::*;
use crate::components::style::{StateStyle, apply_state_style};
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

/// Callback that receives the next on/off value.
pub(super) type OnChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// State and wiring shared by two-state controls.
#[derive(Block)]
#[block(level = Control)]
pub(super) struct Toggle {
    base: ControlData,
    state: Toggled,
    label: Option<Msg>,
    position: Option<(usize, usize)>,
    on_change: Option<OnChange>,
}

impl Toggle {
    pub(super) fn new(id: impl Into<ElementId>, role: Role, on: bool) -> Self {
        let mut base = ControlData::new(id, role);
        base.frame.shape = Shape::new(Radius::Sm, Border::None);
        Self {
            base,
            state: Toggled::from(on),
            label: None,
            position: None,
            on_change: None,
        }
    }

    pub(super) fn id(&self) -> &ElementId {
        &self.base.id
    }

    pub(super) fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Marks the control as partly on (a checkbox with some children checked).
    pub(super) fn mixed(mut self, mixed: bool) -> Self {
        if mixed {
            self.state = Toggled::Mixed;
        }
        self
    }

    /// Announces the control as item `position` of `size` (both 1-based).
    pub(super) fn position_in_set(mut self, position: usize, size: usize) -> Self {
        self.position = Some((position, size));
        self
    }

    pub(super) fn on_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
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
    ) -> Stateful<Div> {
        let (state, disabled) = (self.state, self.base.disabled);
        let visible = self.label.as_ref().map(Msg::resolve);
        if self.base.name.is_none() {
            self.base.name = self.label.clone();
        }
        debug_assert!(
            self.base.name.is_some(),
            "toggle `{}` has no spoken name",
            self.base.id
        );
        let mark_id = self.base.child_id(mark_name);
        let state_style = mark_style.overlay(&self.base.states);
        let gap = cx.theme().metrics.spacing_2;

        let row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(gap))
            .cursor_pointer();
        // `Layer::Page` paints a fill; a toggle row sits on its parent, so clear it.
        // REQUEST: a `Layer::None` in `visual/layer.rs`, then drop this override.
        let mut element = self
            .base
            .wire(row, window, cx)
            .bg(transparent_black())
            .aria_toggled(state);
        let theme = cx.theme();
        let metrics = &theme.metrics;
        if let Some((position, size)) = self.position {
            element = element
                .aria_position_in_set(position)
                .aria_size_of_set(size);
        }

        if !disabled && let Some(on_change) = self.on_change {
            // A partly-on control turns fully on, as native checkboxes do.
            let next = state != Toggled::True;
            element = element.on_click(move |_event, window, cx| on_change(next, window, cx));
        }

        // The mark keeps its size however long the label is.
        let mark = fill_mark(
            apply_state_style(div().id(mark_id), &state_style, disabled),
            theme,
            disabled,
        )
        .flex_none();
        element = element.child(mark);
        if let Some(label) = visible {
            // `min_w_0` lets the label shrink below its text width, so a long
            // label wraps inside the row instead of spilling past it.
            element = element.child(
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
        element
    }
}
