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
use greece_macros::Block;

use super::input::edit::{Command, Selection, apply};
use super::input::keys::{KeyAction, action_for};
use super::input::{clipboard_text, set_clipboard_text};
use crate::blocks::ControlData;
use crate::components::style::StateStyle;
use crate::interactive::{Interaction, interactive};
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

type ChangeCallback = Rc<dyn Fn(String, &mut Window, &mut App)>;

/// A controlled text input.
///
/// The component never mutates its value. It computes the next value and
/// reports it through `on_change`; the application stores it and renders again.
#[derive(IntoElement, Block)]
#[block(level = Control)]
pub struct TextInput {
    base: ControlData,
    value: SharedString,
    placeholder: Option<Msg>,
    label: Option<Msg>,
    description: Option<Msg>,
    invalid: bool,
    clearable: bool,
    rows: usize,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    on_change: Option<ChangeCallback>,
    on_submit: Option<ChangeCallback>,
}

impl TextInput {
    /// Creates a text input with a stable id and the current controlled value.
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        Self {
            base: ControlData::new(id, Role::TextInput),
            value: value.into(),
            placeholder: None,
            label: None,
            description: None,
            invalid: false,
            clearable: false,
            rows: 1,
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
            .base
            .name
            .as_ref()
            .or(self.label.as_ref())
            .or(self.placeholder.as_ref())
            .map(Msg::resolve);
        debug_assert!(
            name.is_some(),
            "text input `{}` has no spoken name",
            self.base.id
        );
        name.unwrap_or_default()
    }

    /// The bordered box: state style, accessibility node and cursor.
    fn frame(
        &mut self,
        theme: &Theme,
        line_height: Pixels,
        focus: FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let metrics = &theme.metrics;
        let focus_color = theme.focus_ring;
        let multiline = self.rows > 1;
        let border = if self.invalid {
            theme.destructive
        } else {
            theme.border
        };
        let hover_border = if self.invalid {
            theme.destructive
        } else {
            theme.border_hover
        };
        self.base.states = StateStyle::new()
            .default(
                gpui::StyleRefinement::default()
                    .bg(theme.surface)
                    .text_color(theme.text_primary)
                    .border_color(border)
                    .rounded(px(metrics.radius_md))
                    .border(px(metrics.border_width))
                    .text_size(px(metrics.font_size_md)),
            )
            .hover(gpui::StyleRefinement::default().border_color(hover_border))
            .disabled(
                gpui::StyleRefinement::default()
                    .bg(theme.surface_hover)
                    .text_color(theme.text_disabled)
                    .border_color(theme.border),
            )
            .overlay(&self.base.states);
        self.base.role = if multiline {
            Role::MultilineTextInput
        } else {
            Role::TextInput
        };
        self.base.focus = Some(focus);
        self.base.name = Some(Msg::from(self.spoken_name()));

        let base = div()
            .flex()
            .flex_row()
            .when(!multiline, |this| this.items_center())
            .when(multiline, |this| this.items_start())
            .gap(px(metrics.spacing_2))
            .w_full()
            .min_h(px(metrics.control_height_md).max(line_height * self.rows as f32))
            .px(px(metrics.spacing_3))
            .py(px(metrics.spacing_2))
            .cursor(if self.base.disabled {
                CursorStyle::OperationNotAllowed
            } else {
                CursorStyle::IBeam
            });
        self.base
            .wire(base, window, cx)
            .aria_value(self.value.clone())
            .when_some(self.placeholder.as_ref().map(Msg::resolve), |this, text| {
                this.aria_placeholder(text)
            })
            .when_some(self.description.as_ref(), |this, text| {
                this.aria_description(text.resolve())
            })
            .focus(move |style| style.border_color(focus_color))
    }
}

impl RenderOnce for TextInput {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let selection = window.use_keyed_state((self.base.id.clone(), "selection"), cx, |_, _| {
            Selection::END
        });
        let own_focus = window.use_keyed_state((self.base.id.clone(), "focus"), cx, |_, cx| {
            cx.focus_handle()
        });
        let focus = self
            .base
            .focus
            .clone()
            .unwrap_or_else(|| own_focus.read(cx).clone());
        let focused = focus.is_focused(window) && !self.base.disabled;

        let value = self.value.clone();
        let multiline = self.rows > 1;
        let placeholder = self.placeholder.as_ref().map(Msg::resolve);
        let line_height = window.line_height();
        let current = (*selection.read(cx)).clamp(&value);

        let mut root = self.frame(&theme, line_height, focus, window, cx);

        if !self.base.disabled {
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
        let clear = (self.clearable && !self.base.disabled && !value.is_empty())
            .then_some(self.on_change.as_ref())
            .flatten()
            .map(|on_change| clear_button(&self.base.id, &theme, on_change.clone(), selection));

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
        if self.base.name.is_none() {
            self.base.name = Some(label);
        }
        self
    }
}
