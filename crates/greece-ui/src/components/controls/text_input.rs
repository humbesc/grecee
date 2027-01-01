//! Controlled single-line and multi-line text input.
//!
//! Responsibility: draw a text field and route keys to the pure editing model
//! in `input/`. The value belongs to the caller: every edit goes out through
//! `on_change` and the caller renders the input again with the new value.
//! The caret and selection live in a window-keyed entity, so the caller need
//! not hold them. The input sits on the `surface` layer.
//!
//! ```ignore
//! TextInput::new("name", self.name.clone())
//!     .placeholder("greece-name")          // a message key
//!     .prefix(icon)                        // slots before and after the text
//!     .clearable()
//!     .on_change(cx.listener(|this, value: &String, _, cx| { /* store it */ }))
//!     .on_submit(|value, window, cx| { /* Enter */ });
//! ```
//!
//! Keys: arrows move; `shift` extends the selection; `ctrl` (`alt` on macOS)
//! moves and deletes by word; `home` and `end` go to line edges; `ctrl-a`
//! selects all; `ctrl-c`, `ctrl-x` and `ctrl-v` use the clipboard (`cmd` on
//! macOS). In a multi-line input `enter` adds a line, `up` and `down` change
//! line and `ctrl-enter` submits. `tab` and `escape` are left to focus
//! movement and to the surrounding [`Form`](super::Form).
//!
//! shortcut: the caret is placed by keys only, not by a click position, and
//! it does not blink. Upgrade when gpui exposes shaped text offsets to
//! elements.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, Div, ElementId, Entity, FocusHandle, KeyDownEvent,
    Pixels, Role, SharedString, Stateful, Window, div, px,
};

use super::input::edit::{Command, Selection, apply};
use super::input::keys::{KeyAction, action_for};
use super::input::{clipboard_text, set_clipboard_text};
use crate::components::style::{StateStyle, apply_state_style};
use crate::interactive::{Interaction, interactive, props};
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

type ChangeCallback = Rc<dyn Fn(String, &mut Window, &mut App)>;

/// A controlled text input.
///
/// The component never mutates its value. It computes the next value and
/// reports it through `on_change`; the application stores it and renders again.
#[derive(IntoElement)]
pub struct TextInput {
    id: ElementId,
    value: SharedString,
    placeholder: Option<Msg>,
    label: Option<Msg>,
    description: Option<Msg>,
    aria_label: Option<Msg>,
    disabled: bool,
    invalid: bool,
    clearable: bool,
    rows: usize,
    focus_handle: Option<FocusHandle>,
    style: StateStyle,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    on_change: Option<ChangeCallback>,
    on_submit: Option<ChangeCallback>,
}

impl TextInput {
    /// Creates a text input with a stable id and the current controlled value.
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value: value.into(),
            placeholder: None,
            label: None,
            description: None,
            aria_label: None,
            disabled: false,
            invalid: false,
            clearable: false,
            rows: 1,
            focus_handle: None,
            style: StateStyle::new(),
            prefix: None,
            suffix: None,
            on_change: None,
            on_submit: None,
        }
    }

    /// Sets the placeholder message shown when the value is empty.
    pub fn placeholder(mut self, placeholder: impl Into<Msg>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Sets a visible label, drawn inside the field before the text.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the accessible description, for a hint or an error message.
    pub fn description(mut self, description: impl Into<Msg>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Marks the value as invalid: the border uses the destructive color.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Makes the input multi-line, at least `rows` lines high.
    pub fn multiline(mut self, rows: usize) -> Self {
        self.rows = rows.max(2);
        self
    }

    /// Shows a button that empties the value while the value is not empty.
    pub fn clearable(mut self) -> Self {
        self.clearable = true;
        self
    }

    /// Adds an element before the text, such as an icon.
    pub fn prefix(mut self, prefix: impl IntoElement) -> Self {
        self.prefix = Some(prefix.into_any_element());
        self
    }

    /// Adds an element after the text, such as a unit.
    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }

    props!();

    /// Reports the next value after an edit. Without it the input is read-only.
    pub fn on_change(mut self, handler: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Alias for [`TextInput::on_change`].
    pub fn on_input(self, handler: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_change(handler)
    }

    /// Reports the current value when Enter is pressed.
    pub fn on_submit(mut self, handler: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(handler));
        self
    }
}

/// Everything a key press needs, captured when the input is drawn.
struct KeyContext {
    value: SharedString,
    selection: Entity<Selection>,
    multiline: bool,
    on_change: Option<ChangeCallback>,
    on_submit: Option<ChangeCallback>,
}

impl KeyContext {
    fn handle(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let Some(action) = action_for(&event.keystroke, self.multiline) else {
            return;
        };
        let current = (*self.selection.read(cx)).clamp(&self.value);
        let command = match action {
            KeyAction::Submit => {
                if let Some(on_submit) = &self.on_submit {
                    on_submit(self.value.to_string(), window, cx);
                    cx.stop_propagation();
                }
                return;
            }
            KeyAction::Copy => {
                self.copy(current, cx);
                cx.stop_propagation();
                return;
            }
            KeyAction::Cut => {
                if current.is_empty() {
                    return;
                }
                self.copy(current, cx);
                Command::Backspace
            }
            KeyAction::Paste => match clipboard_text(cx) {
                Some(text) => Command::Insert(text),
                None => return,
            },
            KeyAction::Edit(command) => command,
        };
        let edits_text = !matches!(command, Command::Move(..) | Command::SelectAll);
        if edits_text && self.on_change.is_none() {
            return;
        }
        let (next, next_selection) = apply(&self.value, current, &command, self.multiline);
        if next_selection != current {
            self.selection.update(cx, |selection, cx| {
                *selection = next_selection;
                cx.notify();
            });
        }
        if next != *self.value
            && let Some(on_change) = &self.on_change
        {
            on_change(next, window, cx);
        }
        cx.stop_propagation();
    }

    fn copy(&self, selection: Selection, cx: &mut App) {
        if !selection.is_empty() {
            let text = self.value[selection.range()].to_owned();
            set_clipboard_text(cx, text);
        }
    }
}

impl TextInput {
    /// The accessible name: the caller's, else the label, else the placeholder.
    fn spoken_name(&self) -> SharedString {
        let name = self
            .aria_label
            .as_ref()
            .or(self.label.as_ref())
            .or(self.placeholder.as_ref())
            .map(Msg::resolve);
        debug_assert!(
            name.is_some(),
            "text input `{}` has no spoken name",
            self.id
        );
        name.unwrap_or_default()
    }

    /// The bordered box: state style, accessibility node and cursor.
    fn frame(
        &self,
        theme: &Theme,
        line_height: Pixels,
        focus: FocusHandle,
        value: &SharedString,
        placeholder: Option<SharedString>,
    ) -> Stateful<Div> {
        let metrics = &theme.metrics;
        let focus_color = theme.border_focused;
        let multiline = self.rows > 1;
        let border = if self.invalid {
            theme.destructive
        } else {
            theme.border
        };
        let style = StateStyle::new()
            .default(
                gpui::StyleRefinement::default()
                    .bg(theme.surface)
                    .text_color(theme.text_primary)
                    .border_color(border)
                    .rounded(px(metrics.radius_md))
                    .border(px(metrics.border_width))
                    .text_size(px(metrics.font_size_md)),
            )
            .hover(gpui::StyleRefinement::default().border_color(theme.border_focused))
            .disabled(
                gpui::StyleRefinement::default()
                    .bg(theme.surface_hover)
                    .text_color(theme.text_disabled)
                    .border_color(theme.border),
            )
            .overlay(&self.style);

        let root = interactive(
            div()
                .flex()
                .flex_row()
                .when(!multiline, |this| this.items_center())
                .when(multiline, |this| this.items_start())
                .gap(px(metrics.spacing_2))
                .w_full()
                .min_h(px(metrics.control_height_md).max(line_height * self.rows as f32))
                .px(px(metrics.spacing_3))
                .py(px(metrics.spacing_2))
                .cursor(if self.disabled {
                    CursorStyle::OperationNotAllowed
                } else {
                    CursorStyle::IBeam
                }),
            Interaction {
                id: self.id.clone(),
                role: if multiline {
                    Role::MultilineTextInput
                } else {
                    Role::TextInput
                },
                label: self.spoken_name(),
                disabled: self.disabled,
                focus: Some(focus),
                focusable: true,
            },
        )
        .aria_value(value.clone())
        .when_some(placeholder.clone(), |this, text| {
            this.aria_placeholder(text)
        })
        .when_some(self.description.as_ref(), |this, text| {
            this.aria_description(text.resolve())
        })
        .focus(move |style| style.border_color(focus_color));
        apply_state_style(root, &style, self.disabled)
    }
}

impl RenderOnce for TextInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let selection =
            window.use_keyed_state((self.id.clone(), "selection"), cx, |_, _| Selection::END);
        let own_focus =
            window.use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle());
        let focus = self
            .focus_handle
            .clone()
            .unwrap_or_else(|| own_focus.read(cx).clone());
        let focused = focus.is_focused(window) && !self.disabled;

        let value = self.value.clone();
        let multiline = self.rows > 1;
        let placeholder = self.placeholder.as_ref().map(Msg::resolve);
        let line_height = window.line_height();
        let current = (*selection.read(cx)).clamp(&value);

        let mut root = self.frame(&theme, line_height, focus, &value, placeholder.clone());

        if !self.disabled {
            let keys = Rc::new(KeyContext {
                value: value.clone(),
                selection: selection.clone(),
                multiline,
                on_change: self.on_change.clone(),
                on_submit: self.on_submit.clone(),
            });
            root = root.on_key_down(move |event, window, cx| keys.handle(event, window, cx));
        }

        let text = body(
            &theme,
            &value,
            placeholder,
            current,
            focused,
            line_height,
            multiline,
        );
        let clear = (self.clearable && !self.disabled && !value.is_empty())
            .then_some(self.on_change.as_ref())
            .flatten()
            .map(|on_change| clear_button(&self.id, &theme, on_change.clone(), selection));

        root.children(self.prefix)
            .children(self.label.map(|label| {
                div()
                    .flex_none()
                    .text_color(theme.text_secondary)
                    .child(label.resolve())
            }))
            .child(text)
            .children(clear)
            .children(self.suffix)
    }
}

/// The text area: the value (or the placeholder) with selection and caret.
fn body(
    theme: &Theme,
    value: &str,
    placeholder: Option<SharedString>,
    selection: Selection,
    focused: bool,
    line_height: gpui::Pixels,
    multiline: bool,
) -> gpui::Div {
    let caret_at = focused.then_some(selection.head);
    let mut column = div().flex().flex_col().flex_1().min_w_0().overflow_hidden();
    if value.is_empty() {
        let hint = placeholder.unwrap_or_default();
        return column.child(
            line(theme, "", 0, None, caret_at, line_height)
                .child(div().text_color(theme.text_secondary).child(hint)),
        );
    }
    let mut start = 0;
    for text in value.split('\n') {
        let end = start + text.len();
        let selected = selection.range();
        let in_line = (selected.start.max(start) < selected.end.min(end))
            .then(|| (selected.start.max(start), selected.end.min(end)));
        let caret = caret_at.filter(|at| (start..=end).contains(at));
        column = column.child(line(theme, text, start, in_line, caret, line_height));
        start = end + 1;
    }
    if multiline {
        column
    } else {
        column.whitespace_nowrap()
    }
}

/// One line of text, cut at the selection edges and the caret.
fn line(
    theme: &Theme,
    text: &str,
    start: usize,
    selected: Option<(usize, usize)>,
    caret: Option<usize>,
    line_height: gpui::Pixels,
) -> gpui::Div {
    let end = start + text.len();
    let mut cuts = vec![start, end];
    cuts.extend(selected.into_iter().flat_map(|(a, b)| [a, b]));
    cuts.extend(caret);
    cuts.sort_unstable();
    cuts.dedup();
    let mut row = div().flex().flex_row().min_h(line_height);
    for (i, &at) in cuts.iter().enumerate() {
        if Some(at) == caret {
            row = row.child(
                div()
                    .flex_none()
                    .w(px(theme.metrics.focus_ring_width))
                    .h(line_height)
                    .bg(theme.text_primary),
            );
        }
        if let Some(&next) = cuts.get(i + 1) {
            let piece = text[at - start..next - start].to_owned();
            let in_selection = selected.is_some_and(|(a, b)| a <= at && next <= b);
            row = row.child(
                div()
                    .flex_none()
                    .when(in_selection, |this| this.bg(theme.selection))
                    .child(piece),
            );
        }
    }
    row
}

/// The small button that empties the value.
fn clear_button(
    id: &ElementId,
    theme: &Theme,
    on_change: ChangeCallback,
    selection: Entity<Selection>,
) -> AnyElement {
    let hover = theme.text_primary;
    interactive(
        div()
            .flex_none()
            .px(px(theme.metrics.spacing_1))
            .text_color(theme.text_secondary)
            .cursor(CursorStyle::PointingHand),
        Interaction {
            id: (id.clone(), "clear").into(),
            role: Role::Button,
            label: Msg::key("greece-text-input-clear").resolve(),
            disabled: false,
            focus: None,
            focusable: true,
        },
    )
    .hover(move |style| style.text_color(hover))
    .on_click(move |_: &ClickEvent, window, cx| {
        selection.update(cx, |selection, cx| {
            *selection = Selection::caret(0);
            cx.notify();
        });
        on_change(String::new(), window, cx);
    })
    .child("\u{00d7}")
    .into_any_element()
}

/// Convenience constructor for a controlled [`TextInput`].
pub fn text_input(id: impl Into<ElementId>, value: impl Into<SharedString>) -> TextInput {
    TextInput::new(id, value)
}

impl super::form::FieldControl for TextInput {
    fn named_by_field(mut self, label: Msg) -> Self {
        if self.aria_label.is_none() {
            self.aria_label = Some(label);
        }
        self
    }
}
