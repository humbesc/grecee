//! The shared core of `Checkbox`, `Switch` and `Radio`.
//!
//! Responsibility: the row layout (mark plus optional label), the disabled
//! label color, the `on_change` wiring and the state layers of a two-state
//! control. Each public component supplies only its mark and its role.

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    App, Div, ElementId, FocusHandle, Role, SharedString, Stateful, Toggled, Window, div, px,
};

use crate::components::style::{StateStyle, apply_state_style};
use crate::interactive::{Interaction, interactive, props};
use crate::theme::{Theme, ThemeContextExt as _};

/// Callback that receives the next on/off value.
pub(super) type OnChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// State and wiring shared by two-state controls.
pub(super) struct Toggle {
    id: ElementId,
    role: Role,
    on: bool,
    label: Option<SharedString>,
    aria_label: Option<SharedString>,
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
            on,
            label: None,
            aria_label: None,
            disabled: false,
            focus_handle: None,
            style: StateStyle::new(),
            on_change: None,
        }
    }

    props!();

    pub(super) fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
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
    pub(super) fn render(
        self,
        mark_name: &'static str,
        mark_style: StateStyle,
        fill_mark: impl FnOnce(Stateful<Div>, &Theme, bool) -> Stateful<Div>,
        cx: &App,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let (on, disabled) = (self.on, self.disabled);
        let label = self
            .aria_label
            .or_else(|| self.label.clone())
            .unwrap_or_else(|| SharedString::from(self.id.to_string()));
        let mark_id = ElementId::NamedChild(Arc::new(self.id.clone()), mark_name.into());
        let state_style = mark_style.overlay(&self.style);

        let mut element = interactive(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(metrics.spacing_2))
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
        .aria_toggled(if on { Toggled::True } else { Toggled::False });

        if !disabled && let Some(on_change) = self.on_change {
            let next = !on;
            element = element.on_click(move |_event, window, cx| on_change(next, window, cx));
        }

        let mark = fill_mark(
            apply_state_style(div().id(mark_id), &state_style, disabled),
            theme,
            disabled,
        );
        element = element.child(mark);
        if let Some(label) = self.label {
            element = element.child(
                div()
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
