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
//!         Field::labelled("email", TextInput::new("email-input", email).invalid(bad))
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
use greece_macros::Block;

use crate::blocks::ControlData;
use crate::blocks::levels::TabStop;
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

type FormCallback = Rc<dyn Fn(&mut Window, &mut App)>;

/// Builds the control once the field knows its label.
type ControlBuilder = Box<dyn FnOnce(Option<Msg>) -> AnyElement>;

/// A control a [`Field`] can name. When the control has no spoken name of its
/// own, the field's label becomes its name, so the input and its label say the
/// same thing to a screen reader.
pub trait FieldControl: IntoElement + 'static {
    /// Returns the control named `label`, unless it already has a spoken name.
    fn named_by_field(self, label: Msg) -> Self;
}

/// A column of [`Field`]s with submit and dismiss keys.
#[derive(IntoElement, Block)]
#[block(level = Control)]
pub struct Form {
    base: ControlData,
    label: Option<Msg>,
    children: Vec<AnyElement>,
    on_submit: Option<FormCallback>,
    on_dismiss: Option<FormCallback>,
}

impl Form {
    /// Creates an empty form with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            base: container_data(id.into(), Role::Form),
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

/// A form or field is a named group: no ring, and it never takes focus.
fn container_data(id: ElementId, role: Role) -> ControlData {
    let mut base = ControlData::new(id, role);
    base.ring = false;
    base.tab_stop = TabStop::Skip;
    base
}

impl ParentElement for Form {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Form {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let spacing = cx.theme().metrics.spacing_4;
        let label = self.label.unwrap_or_else(|| Msg::key("greece-form-label"));
        let (on_submit, on_dismiss) = (self.on_submit, self.on_dismiss);
        self.base.name = Some(label);
        self.base
            .wire(div().flex().flex_col().gap(px(spacing)), window, cx)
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
#[derive(IntoElement, Block)]
#[block(level = Control)]
pub struct Field {
    base: ControlData,
    control: ControlBuilder,
    label: Option<Msg>,
    hint: Option<Msg>,
    error: Option<Msg>,
    required: bool,
}

impl Field {
    /// Creates a field around any `control`. The control must carry its own
    /// spoken name; use [`Field::labelled`] to let the field's label name it.
    pub fn new(id: impl Into<ElementId>, control: impl IntoElement + 'static) -> Self {
        Self::with_builder(id.into(), Box::new(move |_| control.into_any_element()))
    }

    /// Creates a field around a control it can name: the field's label also
    /// becomes the control's spoken name, unless the control has its own.
    pub fn labelled(id: impl Into<ElementId>, control: impl FieldControl) -> Self {
        Self::with_builder(
            id.into(),
            Box::new(move |label| match label {
                Some(label) => control.named_by_field(label).into_any_element(),
                None => control.into_any_element(),
            }),
        )
    }

    fn with_builder(id: ElementId, control: ControlBuilder) -> Self {
        Self {
            base: container_data(id, Role::Group),
            control,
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
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let metrics = &theme.metrics;
        let label = self.label.as_ref().map(Msg::resolve);
        let note = self.error.as_ref().or(self.hint.as_ref()).map(Msg::resolve);
        debug_assert!(
            label.is_some(),
            "field `{}` has no spoken name",
            self.base.id
        );
        let name = label.clone().unwrap_or_default();
        let marker = self
            .required
            .then(|| Msg::key("greece-field-required").resolve());
        let note_color = if self.error.is_some() {
            theme.destructive
        } else {
            theme.text_secondary
        };
        self.base.name = Some(name.into());
        self.base
            .wire(
                div().flex().flex_col().gap(px(metrics.spacing_1)),
                window,
                cx,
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
                    .children(
                        marker.map(|marker| div().text_color(theme.destructive).child(marker)),
                    )
            }))
            .child((self.control)(self.label.clone()))
            .children(note.map(|note| {
                div()
                    .text_size(px(metrics.font_size_xs))
                    .text_color(note_color)
                    .child(note)
            }))
    }
}
