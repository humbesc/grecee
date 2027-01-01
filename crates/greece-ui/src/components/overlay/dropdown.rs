//! A select: a trigger that shows the chosen option and a menu of options.
//!
//! Responsibility: hold the open flag and the trigger, and turn a list of
//! option labels into a [`Menu`] inside a [`Popover`]. The chosen index stays
//! with the caller (controlled); floating and row navigation are the business
//! of `Popover` and `Menu`.
//!
//! Layer: the trigger sits on whatever surface holds it; the list is on the
//! `popover` layer. States: default, hover, pressed, focus-visible, disabled,
//! open. With no valid choice the trigger shows the placeholder message.
//!
//! Keyboard (WAI-ARIA select-only combobox): Enter or Space toggles the list,
//! Down or Up on the trigger opens it. In the list: Down, Up, Home and End
//! move, typing letters jumps to a matching option, Enter or Space picks,
//! Escape closes and returns focus to the trigger. Disabled options are
//! skipped.
//!
//! ```ignore
//! Dropdown::new("size", Some(1))
//!     .label("demo-size")
//!     .option("demo-small")
//!     .option("demo-large")
//!     .on_change(|index, _window, _cx| { /* store `index` */ });
//! ```

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    App, ElementId, Entity, FocusHandle, KeyDownEvent, Pixels, Role, SharedString,
    StyleRefinement, Window, div, px,
};

use super::{Menu, MenuItem, Placement, Popover};
use crate::components::style::{StateStyle, apply_state_style};
use crate::interactive::{Interaction, interactive};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// The arrow at the end of the trigger: a glyph, so it takes the text color and size.
const CHEVRON: &str = "\u{25be}";

/// Trigger width in control heights, so a short value does not make a tiny field.
const MIN_WIDTH_CONTROLS: f32 = 5.0;

/// Callback that receives the index of the chosen option.
type OnPick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// One option of a [`Dropdown`].
struct DropdownOption {
    label: Msg,
    disabled: bool,
}

/// How the trigger looks. A field fills its row; a button hugs its content.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Field,
    Button,
}

/// A controlled select.
#[derive(IntoElement)]
pub struct Dropdown {
    id: ElementId,
    selected: Option<usize>,
    options: Vec<DropdownOption>,
    placeholder: Msg,
    label: Option<Msg>,
    caption: Option<Msg>,
    look: Look,
    placement: Placement,
    disabled: bool,
    aria_label: Option<Msg>,
    focus_handle: Option<FocusHandle>,
    style: StateStyle,
    on_change: Option<OnPick>,
    close_on_leave: bool,
    max_width: Option<Pixels>,
}

impl Dropdown {
    /// Creates an empty select. `selected` is the index of the chosen option.
    pub fn new(id: impl Into<ElementId>, selected: Option<usize>) -> Self {
        Self {
            id: id.into(),
            selected,
            options: Vec::new(),
            placeholder: Msg::key("greece-select-placeholder"),
            label: None,
            caption: None,
            look: Look::Field,
            placement: Placement::BottomStart,
            disabled: false,
            aria_label: None,
            focus_handle: None,
            style: StateStyle::new(),
            on_change: None,
            close_on_leave: true,
            max_width: None,
        }
    }

    /// Adds an option. A `&'static str` is an i18n key.
    pub fn option(mut self, label: impl Into<Msg>) -> Self {
        self.options.push(DropdownOption {
            label: label.into(),
            disabled: false,
        });
        self
    }

    /// Adds an option that cannot be chosen.
    pub fn disabled_option(mut self, label: impl Into<Msg>) -> Self {
        self.options.push(DropdownOption {
            label: label.into(),
            disabled: true,
        });
        self
    }

    /// Sets what the trigger shows while nothing valid is chosen.
    pub fn placeholder(mut self, placeholder: impl Into<Msg>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Names the select for assistive technology. Without it the caption names the select; with neither, debug builds assert.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Closes the open list when the pointer leaves it (see
    /// [`Menu::close_on_leave`]). On by default; pass `false` to keep it open
    /// until a pick, Escape or an outside click.
    pub fn close_on_leave(mut self, close: bool) -> Self {
        self.close_on_leave = close;
        self
    }

    /// Caps the trigger's width. A longer chosen label is cut with an
    /// ellipsis instead of widening the trigger. Without it the trigger still
    /// shrinks to its parent's width and cuts the label there.
    pub fn max_width(mut self, width: impl Into<Pixels>) -> Self {
        self.max_width = Some(width.into());
        self
    }

    /// Sets the side the list opens on. It flips when it does not fit.
    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// Sets whether the control is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Overrides the accessible name. A `&'static str` is an i18n key.
    pub fn aria_label(mut self, label: impl Into<Msg>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Tracks a caller-owned focus handle.
    pub fn focus_handle(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    /// Adds semantic state styling on top of the active theme.
    pub fn style(mut self, style: impl Into<StateStyle>) -> Self {
        self.style = style.into();
        self
    }

    /// Reports the index of the option the user chose.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Shows `caption` before the value, and draws the trigger as a button.
    pub(super) fn captioned(mut self, caption: impl Into<Msg>) -> Self {
        self.caption = Some(caption.into());
        self.look = Look::Button;
        self
    }
}

/// Whether the list is open, and where focus returns to. Lives in a keyed entity.
struct SelectState {
    open: bool,
    /// Counts openings. The popover outlives `open` while it fades out, so the
    /// menu id carries this to give each opening a fresh menu that takes focus.
    opens: u32,
    focus: FocusHandle,
}

impl SelectState {
    fn show(&mut self) {
        if !self.open {
            self.opens += 1;
        }
        self.open = true;
    }
}

/// The text the trigger shows: the chosen label, else `None` for the placeholder.
fn chosen<T>(selected: Option<usize>, labels: &[T]) -> Option<&T> {
    selected.and_then(|i| labels.get(i))
}

/// Whether `key` opens a closed list from the trigger.
fn opens_list(key: &str) -> bool {
    matches!(key, "down" | "up")
}

impl Dropdown {
    fn trigger_style(&self, cx: &App) -> StateStyle {
        let theme = cx.theme();
        let base = StyleRefinement::default()
            .rounded(px(theme.metrics.radius_md))
            .border(px(theme.metrics.border_width))
            .border_color(theme.border)
            .bg(theme.surface)
            .text_color(theme.text_primary)
            .text_size(px(theme.metrics.font_size_md));
        StateStyle::new()
            .default(base)
            .hover(StyleRefinement::default().bg(theme.surface_hover))
            .pressed(StyleRefinement::default().bg(theme.surface_active))
            .disabled(
                StyleRefinement::default()
                    .bg(theme.surface_hover)
                    .text_color(theme.text_disabled),
            )
            .overlay(&self.style)
    }

    fn menu(&self, opens: u32, selected: Option<usize>, name: SharedString, close: Rc<CloseFn>) -> Menu {
        let mut menu = Menu::new(ElementId::NamedChild(
            Arc::new(self.id.clone()),
            format!("menu-{opens}").into(),
        ))
        .aria_label(Msg::literal(name))
        .autofocus(true)
        .close_on_leave(self.close_on_leave)
        // The Popover around the list already closes on an outside click.
        .close_on_outside_click(false)
        .occlude(true)
        .on_close(move |window, cx| close(window, cx));
        for (i, option) in self.options.iter().enumerate() {
            let mut item = MenuItem::new(
                ElementId::NamedChild(Arc::new(self.id.clone()), format!("option-{i}").into()),
                option.label.clone(),
            )
            .checked(selected == Some(i))
            .disabled(option.disabled);
            if let Some(on_change) = self.on_change.clone() {
                item = item.on_select(move |window, cx| on_change(i, window, cx));
            }
            menu = menu.item(item);
        }
        menu
    }
}

/// Closes the list and puts focus back on the trigger.
type CloseFn = dyn Fn(&mut Window, &mut App);

impl RenderOnce for Dropdown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state: Entity<SelectState> =
            window.use_keyed_state((self.id.clone(), "select-state"), cx, |_, cx| SelectState {
                open: false,
                opens: 0,
                focus: cx.focus_handle().tab_stop(true),
            });
        let (open, opens, own_focus) = {
            let s = state.read(cx);
            (s.open && !self.disabled, s.opens, s.focus.clone())
        };
        let focus = self.focus_handle.clone().unwrap_or(own_focus);
        let name = self.spoken_name();

        let close: Rc<CloseFn> = {
            let (state, focus) = (state.clone(), focus.clone());
            Rc::new(move |window, cx| {
                state.update(cx, |s, _| s.open = false);
                window.focus(&focus, cx);
                window.refresh();
            })
        };
        let menu = self.menu(opens, self.selected, name.clone(), close);
        let trigger = self.trigger(&state, focus, open, name.clone(), cx);

        let dismiss = state.clone();
        Popover::new(ElementId::NamedChild(
            Arc::new(self.id.clone()),
            "popover".into(),
        ))
        .open(open)
        .placement(self.placement)
        .aria_label(Msg::literal(name))
        .on_dismiss(move |window, cx| {
            dismiss.update(cx, |s, _| s.open = false);
            window.refresh();
        })
        .trigger(trigger)
        .content(menu)
    }
}

impl Dropdown {
    /// The accessible name: the aria label, the label, else the caption. An id is not a
    /// spoken name, so a select with neither asserts in debug builds.
    fn spoken_name(&self) -> SharedString {
        let name = self
            .aria_label
            .as_ref()
            .or(self.label.as_ref())
            .or(self.caption.as_ref())
            .map(Msg::resolve);
        debug_assert!(
            name.is_some(),
            "Dropdown {} needs .label() or .caption()",
            self.id
        );
        name.unwrap_or_default()
    }

    /// The closed select: a combo box that opens the list.
    fn trigger(
        &self,
        state: &Entity<SelectState>,
        focus: FocusHandle,
        open: bool,
        name: SharedString,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let metrics = &theme.metrics;
        let disabled = self.disabled;
        let state_style = self.trigger_style(cx);
        let placeholder = self.placeholder.resolve();
        let labels: Vec<SharedString> = self.options.iter().map(|o| o.label.resolve()).collect();
        let value = chosen(self.selected, &labels).cloned();

        let mut trigger = interactive(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(metrics.spacing_2))
                .px(px(metrics.spacing_3))
                .min_h(px(metrics.control_height_md))
                .when(self.look == Look::Field, |d| {
                    d.min_w(px(metrics.control_height_md * MIN_WIDTH_CONTROLS))
                })
                .when_some(self.max_width, |d, w| d.max_w(w))
                .cursor_pointer(),
            Interaction {
                id: self.id.clone(),
                role: Role::ComboBox,
                label: name,
                disabled,
                focus: Some(focus),
                focusable: true,
            },
        )
        .aria_expanded(open)
        .focus_visible(|style| style.border_color(theme.border_focused));
        trigger = match &value {
            Some(value) => trigger.aria_value(value.clone()),
            None => trigger.aria_placeholder(placeholder.clone()),
        };
        trigger = apply_state_style(trigger, &state_style, disabled);
        if !disabled {
            trigger = open_on_input(trigger, state);
        }
        let dim = if disabled {
            theme.text_disabled
        } else {
            theme.text_secondary
        };
        if let Some(caption) = &self.caption {
            trigger = trigger.child(
                div()
                    .flex_none()
                    .text_color(dim)
                    .child(caption.resolve()),
            );
        }
        let shown = value.is_some();
        let text = value.unwrap_or(placeholder.clone());
        trigger
            .child(value_cell(
                text,
                labels.into_iter().chain(std::iter::once(placeholder)),
                (!shown && !disabled).then_some(theme.text_secondary),
            ))
            .child(
                div()
                    .flex_none()
                    .text_size(px(metrics.font_size_sm))
                    .text_color(dim)
                    .child(CHEVRON),
            )
    }
}

/// The value cell. Its width is the widest option (or the placeholder), so
/// picking a longer or shorter option never resizes the trigger: every label
/// is laid out invisibly at zero height, and the shown text sits on top.
/// `min_w_0` lets the cell still shrink under a `max_width` or a narrow parent;
/// the shown text is then cut with an ellipsis.
fn value_cell(
    text: SharedString,
    all: impl IntoIterator<Item = SharedString>,
    color: Option<gpui::Hsla>,
) -> impl IntoElement {
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .children(all.into_iter().map(|label| {
            div()
                .invisible()
                .h(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(label)
        }))
        .child(
            div()
                .w_full()
                .truncate()
                .when_some(color, |d, c| d.text_color(c))
                .child(text),
        )
}

/// Click toggles the list. The open keys show it.
fn open_on_input<T: InteractiveElement + StatefulInteractiveElement>(
    trigger: T,
    state: &Entity<SelectState>,
) -> T {
    let (click_state, key_state) = (state.clone(), state.clone());
    trigger
        .on_click(move |_, window, cx| {
            click_state.update(cx, |s, _| {
                if s.open {
                    s.open = false;
                } else {
                    s.show();
                }
            });
            window.refresh();
        })
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if opens_list(&event.keystroke.key) {
                key_state.update(cx, |s, _| s.show());
                cx.stop_propagation();
                window.refresh();
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chosen_is_none_when_out_of_range_or_unset() {
        let labels = ["a", "b"];
        assert_eq!(chosen(Some(1), &labels), Some(&"b"));
        assert_eq!(chosen(Some(2), &labels), None);
        assert_eq!(chosen(None, &labels), None);
    }

    #[test]
    fn only_vertical_arrows_open_from_the_trigger() {
        assert!(opens_list("down") && opens_list("up"));
        assert!(!opens_list("enter") && !opens_list("left"));
    }
}
