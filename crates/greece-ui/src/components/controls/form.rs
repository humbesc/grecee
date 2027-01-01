//! A form that groups labeled fields.
//!
//! Responsibility: be the column that holds labeled fields. Its submit and
//! dismiss keys only call the callbacks given. Fields do not own values.
//!
//! ```ignore
//! Form::new("signup")
//!     .on_submit(|_window, _cx| { /* save */ })
//!     .on_dismiss(|_window, _cx| { /* close */ })
//!     .child(
//!         Field::new("email", TextInput::new("email-input", email).invalid(bad))
//!             .label("greece-email")
//!             .hint("greece-email-hint")
//!             .error_if(bad, "greece-email-error"),
//!     );
//! ```
//!
//! Keys: `enter` in a field that does not use it (a single-line
//! [`TextInput`](super::TextInput) without `on_submit`) submits the form;
//! `escape` dismisses it; `tab` and `shift-tab` step focus between the
//! controls in document order.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, App, ElementId, Role, Window, div, px};

use crate::interactive::{Interaction, interactive};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

type FormCallback = Rc<dyn Fn(&mut Window, &mut App)>;

/// A column of [`Field`]s with submit and dismiss keys.
#[derive(IntoElement)]
pub struct Form {
    id: ElementId,
    label: Option<Msg>,
    children: Vec<AnyElement>,
    on_submit: Option<FormCallback>,
    on_dismiss: Option<FormCallback>,
}

impl Form {
    /// Creates an empty form with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            children: Vec::new(),
            on_submit: None,
            on_dismiss: None,
        }
    }

    /// Sets the accessible name message. The default is "Form".
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Runs when `enter` reaches the form.
    pub fn on_submit(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(handler));
        self
    }

    /// Runs when `escape` reaches the form.
    pub fn on_dismiss(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Form {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Form {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let spacing = cx.theme().metrics.spacing_4;
        let label = self.label.unwrap_or_else(|| Msg::key("greece-form-label"));
        let (on_submit, on_dismiss) = (self.on_submit, self.on_dismiss);
        interactive(
            div().flex().flex_col().gap(px(spacing)),
            Interaction {
                id: self.id,
                role: Role::Form,
                label: label.resolve(),
                disabled: false,
                focus: None,
                focusable: false,
            },
        )
        .on_key_down(move |event, window, cx| {
            if event.keystroke.modifiers.number_of_modifiers() > 0 {
                return;
            }
            let handler = match event.keystroke.key.as_str() {
                "enter" => &on_submit,
                "escape" => &on_dismiss,
                _ => return,
            };
            if let Some(handler) = handler {
                handler(window, cx);
                cx.stop_propagation();
            }
        })
        .children(self.children)
    }
}

/// A label, a control, and an optional hint or error.
///
/// The error replaces the hint while it is set. Both are also the field's
/// accessible description.
#[derive(IntoElement)]
pub struct Field {
    id: ElementId,
    control: AnyElement,
    label: Option<Msg>,
    hint: Option<Msg>,
    error: Option<Msg>,
    required: bool,
}

impl Field {
    /// Creates a field around `control`.
    pub fn new(id: impl Into<ElementId>, control: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            control: control.into_any_element(),
            label: None,
            hint: None,
            error: None,
            required: false,
        }
    }

    /// Sets the label message drawn above the control.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the hint message drawn below the control.
    pub fn hint(mut self, hint: impl Into<Msg>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Sets the error message, or clears it with `None`.
    pub fn error(mut self, error: Option<Msg>) -> Self {
        self.error = error;
        self
    }

    /// Sets the error message only when `invalid` is true.
    pub fn error_if(self, invalid: bool, error: impl Into<Msg>) -> Self {
        self.error(invalid.then(|| error.into()))
    }

    /// Marks the field as required: the label gets a marker.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }
}

impl RenderOnce for Field {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let label = self.label.as_ref().map(Msg::resolve);
        let note = self.error.as_ref().or(self.hint.as_ref()).map(Msg::resolve);
        debug_assert!(label.is_some(), "field `{}` has no spoken name", self.id);
        let name = label.clone().unwrap_or_default();
        let marker = self
            .required
            .then(|| Msg::key("greece-field-required").resolve());
        let note_color = if self.error.is_some() {
            theme.destructive
        } else {
            theme.text_secondary
        };
        interactive(
            div().flex().flex_col().gap(px(metrics.spacing_1)),
            Interaction {
                id: self.id,
                role: Role::Group,
                label: name,
                disabled: false,
                focus: None,
                focusable: false,
            },
        )
        .when_some(note.clone(), |this, note| this.aria_description(note))
        .children(label.map(|label| {
            div()
                .flex()
                .flex_row()
                .gap(px(metrics.spacing_1))
                .text_size(px(metrics.font_size_sm))
                .text_color(theme.text_secondary)
                .child(label)
                .children(marker.map(|marker| div().text_color(theme.destructive).child(marker)))
        }))
        .child(self.control)
        .children(note.map(|note| {
            div()
                .text_size(px(metrics.font_size_xs))
                .text_color(note_color)
                .child(note)
        }))
    }
}
