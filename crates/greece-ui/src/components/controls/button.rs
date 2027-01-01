//! The one button: every variant, size, shape and content slot.
//!
//! Responsibility: turn a button description (variant, size, shape, content,
//! state flags, look overrides) into one accessible, themed element.
//! `IconButton` and `SplitButton` are built from it.
//!
//! Layer: `control` (plan 7.3). Frosted buttons use the `glass` layer.
//! States: default, hover, pressed, focus-visible, disabled, selected, toggled.
//! There is no animated part, so nothing reads the motion preference.
//!
//! Keyboard: Tab and Shift-Tab move focus to and from the button. Enter and
//! Space activate it, because GPUI turns them into a click on a focused
//! element. A disabled button is not a tab stop.
//!
//! ```ignore
//! Button::new("save", "Save")                   // literal text
//!     .variant(ButtonVariant::Primary)
//!     .icon("icons/save.svg")
//!     .on_click(|_, _, _| {});
//! Button::bare("open").label(Msg::key("app-open")).trailing("icons/chevron.svg");
//! ```

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, Hsla, Pixels, SharedString, Stateful,
    Toggled, Window, div, px,
};

pub use super::button_style::{ButtonShape, ButtonSize, ButtonVariant};
use super::button_style::{Flags, Look, clear, layer, resolve_style};
use crate::components::style::{StateStyle, apply_state_style};
use crate::components::{Icon, IconSource, Tooltip};
use crate::interactive::{Interaction, interactive, props};
use crate::msg::Msg;
use crate::surface::Glass;
use crate::theme::{Theme, ThemeContextExt as _};

/// Share of the icon size used for the status dot.
const STATUS_DOT_SHARE: f32 = 0.5;

type Handler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Content slots, in the order they are laid out.
#[derive(Default)]
struct Content {
    leading: Option<AnyElement>,
    icon: Option<IconSource>,
    label: Option<Msg>,
    beside: Option<AnyElement>,
    detail: Option<Msg>,
    aside: Option<AnyElement>,
    trailing: Option<IconSource>,
}

/// The widest label (by characters) of `labels` and `current`, used to keep a
/// button's width fixed while its label changes.
///
/// shortcut: widths are compared by character count, not measured text, so a
/// proportional font can be a few pixels off. Upgrade when text measuring is
/// available to components.
fn widest<'a>(labels: impl IntoIterator<Item = &'a SharedString>) -> Option<&'a SharedString> {
    labels.into_iter().max_by_key(|label| label.chars().count())
}

/// A button with a stable identity, accessible role, and theme-driven styling.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    content: Content,
    look: Look,
    flags: Flags,
    variant: ButtonVariant,
    size: ButtonSize,
    shape: ButtonShape,
    extent: Option<Pixels>,
    disabled: bool,
    tooltip: Option<Msg>,
    reserve: Vec<Msg>,
    focus_handle: Option<FocusHandle>,
    aria_label: Option<SharedString>,
    style: StateStyle,
    on_click: Option<Handler>,
}

impl Button {
    /// Creates a button with a stable element id and a literal visible label.
    /// For a translated label use [`Button::bare`] and [`Button::label`].
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::bare(id).label(Msg::literal(label))
    }

    /// Creates a button with no content yet.
    pub fn bare(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            content: Content::default(),
            look: Look::default(),
            flags: Flags::default(),
            variant: ButtonVariant::default(),
            size: ButtonSize::default(),
            shape: ButtonShape::default(),
            extent: None,
            disabled: false,
            tooltip: None,
            reserve: Vec::new(),
            focus_handle: None,
            aria_label: None,
            style: StateStyle::new(),
            on_click: None,
        }
    }

    /// Sets the visible label.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.content.label = Some(label.into());
        self
    }

    /// Adds a leading icon.
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.content.icon = Some(icon.into());
        self
    }

    /// Puts an element before the icon and label.
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.content.leading = Some(element.into_any_element());
        self
    }

    /// Puts an element right after the label.
    pub fn beside(mut self, element: impl IntoElement) -> Self {
        self.content.beside = Some(element.into_any_element());
        self
    }

    /// Adds secondary text after the label.
    pub fn detail(mut self, detail: impl Into<Msg>) -> Self {
        self.content.detail = Some(detail.into());
        self
    }

    /// Puts an element at the far end of the button.
    pub fn aside(mut self, element: impl IntoElement) -> Self {
        self.content.aside = Some(element.into_any_element());
        self
    }

    /// Adds an icon after everything else, such as a chevron.
    pub fn trailing(mut self, icon: impl Into<IconSource>) -> Self {
        self.content.trailing = Some(icon.into());
        self
    }

    /// Sets the visual variant.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the shape.
    pub fn shape(mut self, shape: ButtonShape) -> Self {
        self.shape = shape;
        self
    }

    /// Makes the button a fixed square of this side, for icon-only controls.
    pub fn extent(mut self, side: Pixels) -> Self {
        self.extent = Some(side);
        self
    }

    /// Marks the button as the selected item of a set.
    pub fn selected(mut self, selected: bool) -> Self {
        self.flags.selected = selected;
        self
    }

    /// Makes the button a toggle and sets whether it is on.
    pub fn toggled(mut self, on: bool) -> Self {
        self.flags.toggled = Some(on);
        self
    }

    /// Announces whether the thing the button controls is open.
    pub fn expanded(mut self, open: bool) -> Self {
        self.flags.expanded = Some(open);
        self
    }

    /// Draws a small status dot of this color before the content.
    pub fn status(mut self, color: Hsla) -> Self {
        self.flags.status = Some(color);
        self
    }

    /// Sets the accent: the fill of a filled variant, else the text color.
    pub fn tint(mut self, color: Hsla) -> Self {
        self.look.tint = Some(color);
        self
    }

    /// Sets an explicit fill and hover fill.
    pub fn fill(mut self, background: Hsla, hover: Hsla) -> Self {
        self.look.fill = Some((background, hover));
        self
    }

    /// Paints the button on the `glass` layer.
    pub fn frosted(mut self) -> Self {
        self.look.frosted = true;
        self
    }

    /// Removes the resting fill. Hover and pressed still show.
    pub fn backgroundless(mut self) -> Self {
        self.look.backgroundless = true;
        self
    }

    /// Removes the hover and pressed layers.
    pub fn hoverless(mut self) -> Self {
        self.look.hoverless = true;
        self
    }

    /// Sets a tooltip. An icon-only button also takes its accessible name
    /// from it when it has no other label.
    pub fn tooltip(mut self, message: impl Into<Msg>) -> Self {
        self.tooltip = Some(message.into());
        self
    }

    /// Keeps the width of the widest of these labels (and the current one)
    /// so the button does not resize when its label changes.
    pub fn reserve(mut self, labels: impl IntoIterator<Item = impl Into<Msg>>) -> Self {
        self.reserve = labels.into_iter().map(Into::into).collect();
        self
    }

    props!();

    /// Registers a click handler.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Sets a custom foreground color for text and icons.
    pub fn text_color(mut self, color: Hsla) -> Self {
        self.look.text = Some(color);
        self
    }

    /// The accessible name: the caller's, else the label, else the tooltip.
    fn accessible_name(&self) -> SharedString {
        self.aria_label
            .clone()
            .or_else(|| self.content.label.as_ref().map(Msg::resolve))
            .or_else(|| self.tooltip.as_ref().map(Msg::resolve))
            .unwrap_or_else(|| SharedString::from(self.id.to_string()))
    }
}

/// The label cell. With a `ghost` (the widest reserved label) the cell is
/// as wide as the ghost and the real label is laid over it.
fn label_cell(label: SharedString, ghost: Option<SharedString>, row: bool) -> AnyElement {
    let cell = div().relative().when(row, |d| d.flex_1().truncate());
    match ghost {
        Some(ghost) => cell
            .child(div().invisible().whitespace_nowrap().child(ghost))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .justify_center()
                    .when(row, |d| d.justify_start())
                    .whitespace_nowrap()
                    .child(label),
            ),
        None => cell.child(label),
    }
    .into_any_element()
}

impl Button {
    /// The root box: direction, gap, radius, border, type size and padding for
    /// the size, shape and icon-only rules.
    fn frame(&self, theme: &Theme) -> Div {
        let metrics = &theme.metrics;
        let (row, barred) = (
            self.shape == ButtonShape::Row,
            self.shape == ButtonShape::Barred,
        );
        let height = px(self.size.height(theme));
        let icon_only = self.content.label.is_none() && self.content.detail.is_none();
        let radius = if row || barred {
            metrics.radius_sm
        } else {
            metrics.radius_md
        };
        let base = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_2))
            .rounded(px(radius))
            .border(px(metrics.border_width))
            .text_size(px(self.size.font(theme)))
            .cursor_pointer()
            .min_h(height);
        match self.extent {
            Some(side) => base.flex_none().justify_center().size(side),
            None if icon_only && self.content.icon.is_some() => {
                base.flex_none().justify_center().min_w(height)
            }
            None if row => base.w_full().justify_start().px(px(metrics.spacing_2)),
            None => base
                .justify_center()
                .px(px(if barred {
                    metrics.spacing_2
                } else {
                    self.size.pad_x(theme)
                }))
                .py(px(metrics.spacing_1)),
        }
    }

    /// The four layers for this button, after shape and look rules.
    fn layers(&self, theme: &Theme) -> StateStyle {
        let mut style = resolve_style(self.variant, &self.look, &self.flags, theme);
        if self.shape != ButtonShape::Standard {
            style = style.overlay(&StateStyle::new().default(layer().border_color(clear(theme))));
        }
        if self.look.backgroundless {
            style = style.overlay(&StateStyle::new().default(layer().bg(clear(theme))));
        }
        style.overlay(&self.style)
    }

    /// Text and icon colors: disabled, the caller's, the tint, or the variant's.
    fn colors(&self, theme: &Theme) -> (Hsla, Hsla) {
        if self.disabled {
            return (theme.text_disabled, theme.text_disabled);
        }
        let text = self
            .look
            .text
            .unwrap_or_else(|| self.variant.foreground(theme));
        let icon = match (self.look.tint, self.variant.filled()) {
            (Some(tint), false) if self.look.text.is_none() => tint,
            _ => text,
        };
        (text, icon)
    }

    /// Adds the accessibility state attributes and the click handler.
    fn wire(&mut self, mut element: Stateful<Div>) -> Stateful<Div> {
        if let Some(on) = self.flags.toggled {
            element = element.aria_toggled(if on { Toggled::True } else { Toggled::False });
        }
        if let Some(open) = self.flags.expanded {
            element = element.aria_expanded(open);
        }
        if self.flags.selected {
            element = element.aria_selected(true);
        }
        if !self.disabled
            && let Some(on_click) = self.on_click.take()
        {
            element = element.on_click(move |event, window, cx| on_click(event, window, cx));
        }
        element
    }

    /// Lays the content slots out in order inside `element`.
    fn fill_content(&mut self, element: Stateful<Div>, theme: &Theme) -> Stateful<Div> {
        let metrics = &theme.metrics;
        let (_, icon_color) = self.colors(theme);
        let icon_size = px(self.size.icon(theme));
        let content = std::mem::take(&mut self.content);
        let label = content.label.as_ref().map(Msg::resolve);
        let ghost = label.as_ref().and_then(|current| {
            let reserved: Vec<SharedString> = self.reserve.iter().map(Msg::resolve).collect();
            widest(reserved.iter().chain(std::iter::once(current))).cloned()
        });
        let secondary = if self.disabled {
            theme.text_disabled
        } else {
            theme.text_secondary
        };
        let dot = self.flags.status.map(|color| {
            div()
                .flex_none()
                .size(px(self.size.icon(theme) * STATUS_DOT_SHARE))
                .rounded(px(metrics.radius_full))
                .bg(color)
        });
        let row = self.shape == ButtonShape::Row;
        element
            .children(content.leading)
            .children(dot)
            .children(
                content
                    .icon
                    .map(|icon| Icon::new(icon).size(icon_size).color(icon_color)),
            )
            .children(label.map(|label| label_cell(label, ghost, row)))
            .children(content.beside)
            .children(content.detail.map(|detail| {
                div()
                    .text_color(secondary)
                    .text_size(px(metrics.font_size_sm))
                    .child(detail.resolve())
            }))
            .children(content.aside.map(|aside| div().ml_auto().child(aside)))
            .children(
                content
                    .trailing
                    .map(|icon| Icon::new(icon).size(icon_size).color(icon_color)),
            )
    }
}

impl RenderOnce for Button {
    fn render(mut self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let focus = theme.focus_ring;
        let style = self.layers(theme);
        let mut element = interactive(
            self.frame(theme),
            Interaction {
                id: self.id.clone(),
                role: gpui::Role::Button,
                label: self.accessible_name(),
                disabled: self.disabled,
                focus: self.focus_handle.take(),
                focusable: true,
            },
        )
        .focus_visible(move |s| s.border_color(focus));
        element = apply_state_style(element, &style, self.disabled);
        if self.look.frosted {
            // After the state style, so the glass fill replaces the resting fill.
            element = element.glass(cx);
        }
        let element = self.wire(element);
        let element = self.fill_content(element, theme);

        let Some(text) = self.tooltip.as_ref().map(Msg::resolve) else {
            return element.into_any_element();
        };
        let tip = ElementId::NamedChild(Arc::new(self.id), "tip".into());
        let wrapped = Tooltip::with_id(tip, text).child(element);
        if self.shape == ButtonShape::Row {
            div().w_full().child(wrapped).into_any_element()
        } else {
            wrapped.into_any_element()
        }
    }
}

/// Convenience constructor for a [`Button`] with a literal label.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id, label)
}

#[allow(dead_code)]
fn _stateful_type_hint(_element: Stateful<gpui::Div>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widest_picks_the_longest_label() {
        let labels: Vec<SharedString> = vec!["Go".into(), "Loading".into(), "Done".into()];
        assert_eq!(widest(&labels).map(|s| s.as_ref()), Some("Loading"));
        assert!(widest(&[] as &[SharedString]).is_none());
    }
}
