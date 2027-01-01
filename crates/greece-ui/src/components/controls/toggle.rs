//! The shared core of `Checkbox`, `Switch` and `Radio`.
//!
//! Responsibility: the row layout (mark plus optional label), the disabled
//! label color, the `on_change` wiring and the state layers of a two-state
//! control. Each public component supplies only its mark and its role.

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    App, Div, ElementId, FocusHandle, Role, Stateful, Toggled, Window, div, px, transparent_black,
};

use crate::components::style::{StateStyle, apply_state_style};
use crate::interactive::{Interaction, interactive, props};
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

/// Callback that receives the next on/off value.
pub(super) type OnChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// State and wiring shared by two-state controls.
pub(super) struct Toggle {
    id: ElementId,
    role: Role,
    state: Toggled,
    label: Option<Msg>,
    position: Option<(usize, usize)>,
    aria_label: Option<Msg>,
    disabled: bool,
    focus_handle: Option<FocusHandle>,
    style: StateStyle,
    on_change: Option<OnChange>,
}

impl Toggle {
    pub(super) fn new(id: impl Into<ElementId>, role: Role, on: bool) -> Self {
        Self {
            id: id.into(),
            role,
            state: Toggled::from(on),
            label: None,
            position: None,
            aria_label: None,
            disabled: false,
            focus_handle: None,
            style: StateStyle::new(),
            on_change: None,
        }
    }

    props!();

    pub(super) fn id(&self) -> &ElementId {
        &self.id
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
    /// The row has a transparent border that turns `border_focused` on keyboard focus.
    pub(super) fn render(
        self,
        mark_name: &'static str,
        mark_style: StateStyle,
        fill_mark: impl FnOnce(Stateful<Div>, &Theme, bool) -> Stateful<Div>,
        cx: &App,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let (state, disabled) = (self.state, self.disabled);
        let visible = self.label.as_ref().map(Msg::resolve);
        let label = self
            .aria_label
            .as_ref()
            .map(Msg::resolve)
            .or_else(|| visible.clone());
        debug_assert!(label.is_some(), "toggle `{}` has no spoken name", self.id);
        let label = label.unwrap_or_default();
        let mark_id = ElementId::NamedChild(Arc::new(self.id.clone()), mark_name.into());
        let state_style = mark_style.overlay(&self.style);

        let mut element = interactive(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(metrics.spacing_2))
                .rounded(px(metrics.radius_sm))
                .border(px(metrics.border_width))
                .border_color(transparent_black())
                .cursor_pointer(),
            Interaction {
                id: self.id,
                role: self.role,
                label,
                disabled,
                focus: self.focus_handle,
                focusable: true,
            },
        )
        .aria_toggled(state)
        .focus_visible(|style| style.border_color(theme.border_focused));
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
