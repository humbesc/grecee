//! The one button: every variant, size, shape and content slot.
//!
//! Responsibility: turn a button description (variant, size, shape, content,
//! state flags, look overrides) into one accessible, themed element.
//! `IconButton` and `SplitButton` are built from it.
//!
//! Layer: `control` (plan 7.3), level `Pressable`. Frosted buttons use the `glass` layer.
//! States: default, hover, pressed, focus-visible, disabled, selected, toggled.
//! Hover and press fade through the Pressable level. The button is drawn as
//! an island (`blocks::island`): a fade redraws the button, not its owner.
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

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, Hsla, Pixels, Role, SharedString,
    Stateful, Toggled, Window, div, px,
};

pub use super::button_style::{ButtonShape, ButtonVariant};
use super::button_style::{Flags, Look, clear, layer, resolve_style};
use crate::Block;
use crate::blocks::{
    island, Border, Control, ControlData, Frame, Layer, PressData, Pressable, Radius, Size, Spacing,
};
use crate::components::style::StateStyle;
use crate::components::{Icon, IconSource, Tooltip};
use crate::msg::Msg;
use crate::surface::Glass;
use crate::theme::{Theme, ThemeContextExt as _};

/// Share of the icon size used for the status dot.
const STATUS_DOT_SHARE: f32 = 0.5;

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
#[derive(IntoElement, Block, Clone)]
#[block(level = Pressable)]
pub struct Button {
    base: PressData,
    content: Content,
    look: Look,
    flags: Flags,
    variant: ButtonVariant,
    shape: ButtonShape,
    extent: Option<Pixels>,
    reserve: Vec<Msg>,
}

impl Button {
    /// Creates a button with a stable element id and a visible label.
    /// For a translated label use [`Button::bare`] and [`Button::label`].
    pub fn new(id: impl Into<ElementId>, label: impl Into<Msg>) -> Self {
        Self::bare(id).label(label)
    }

    /// Creates a button with no content yet.
    pub fn bare(id: impl Into<ElementId>) -> Self {
        let mut control = ControlData::new(id, Role::Button);
        control.frame.layer = Layer::Control;
        control.frame.gap = Some(Spacing::S2);
        // The ring is drawn in `render` on the button's own border (see there).
        control.ring = false;
        Self {
            base: PressData::new(control),
            content: Content::default(),
            look: Look::default(),
            flags: Flags::default(),
            variant: ButtonVariant::default(),
            shape: ButtonShape::default(),
            extent: None,
            reserve: Vec::new(),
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

    /// Keeps the width of the widest of these labels (and the current one)
    /// so the button does not resize when its label changes.
    pub fn reserve(mut self, labels: impl IntoIterator<Item = impl Into<Msg>>) -> Self {
        self.reserve = labels.into_iter().map(Into::into).collect();
        self
    }

    /// Sets a custom foreground color for text and icons.
    pub fn text_color(mut self, color: Hsla) -> Self {
        self.look.text = Some(color);
        self
    }

    /// The accessible name: the caller's, else the label, else the tooltip.
    fn accessible_name(&self) -> Option<Msg> {
        let control = &self.base.control;
        control
            .name
            .clone()
            .or_else(|| self.content.label.clone())
            .or_else(|| self.base.tooltip.clone())
    }

    // shortcut: inherent forwarders of the level traits, so callers that do not
    // import `blocks::prelude` still compile. Remove in phase 7 (design 8.1 #1).

    /// Sets whether the button is disabled.
    pub fn disabled(self, disabled: bool) -> Self {
        Control::disabled(self, disabled)
    }

    /// Sets the accessible name. A `&'static str` is a message key.
    pub fn aria_label(self, label: impl Into<Msg>) -> Self {
        Control::aria_label(self, label)
    }

    /// Tracks a caller-owned focus handle.
    pub fn focus_handle(self, focus_handle: &FocusHandle) -> Self {
        Control::focus_handle(self, focus_handle)
    }

    /// Adds semantic state styling on top of the active theme.
    pub fn style(self, style: impl Into<StateStyle>) -> Self {
        Control::style(self, style)
    }

    /// Sets the size.
    pub fn size(self, size: Size) -> Self {
        Frame::size(self, size)
    }

    /// Sets a tooltip. An icon-only button also takes its accessible name
    /// from it when it has no other label.
    pub fn tooltip(self, message: impl Into<Msg>) -> Self {
        Pressable::tooltip(self, message)
    }

    /// Announces whether the thing the button controls is open.
    pub fn expanded(self, open: bool) -> Self {
        Pressable::expanded(self, open)
    }

    /// Registers a click handler.
    pub fn on_click(self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        Pressable::on_click(self, handler)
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
    /// The root box: direction, type size and padding for the size, shape
    /// and icon-only rules. Radius, border and gap come from the frame level.
    fn root_box(&self, theme: &Theme) -> Div {
        let metrics = &theme.metrics;
        let size = self.base.control.frame.size;
        let (row, barred) = (
            self.shape == ButtonShape::Row,
            self.shape == ButtonShape::Barred,
        );
        let height = px(size.height(theme));
        let icon_only = self.content.label.is_none() && self.content.detail.is_none();
        let base = div()
            .flex()
            .flex_row()
            .items_center()
            .text_size(px(size.font(theme)))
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
                    size.pad_x(theme)
                }))
                .py(px(metrics.spacing_1)),
        }
    }

    /// The four layers for this button, after shape and look rules.
    fn layers(&self, theme: &Theme, cx: &App) -> StateStyle {
        // The Control layer paints a fill; variants without one stay clear.
        let mut style = StateStyle::new()
            .default(layer().bg(clear()))
            .overlay(&resolve_style(self.variant, &self.look, &self.flags, theme));
        if self.shape != ButtonShape::Standard {
            style = style.overlay(&StateStyle::new().default(layer().border_color(clear())));
        }
        if self.look.backgroundless {
            style = style.overlay(&StateStyle::new().default(layer().bg(clear())));
        }
        style = style.overlay(&self.base.control.states);
        if self.look.frosted {
            // After the caller's layers, so the glass fill replaces the resting
            // fill. Disabled too, as before.
            let glass =
                StateStyle::new().layers(layer().glass(cx), layer(), layer(), layer().glass(cx));
            style = style.overlay(&glass);
        }
        style
    }

    /// Text and icon colors: disabled, the caller's, the tint, or the variant's.
    fn colors(&self, theme: &Theme) -> (Hsla, Hsla) {
        if self.base.control.disabled {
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

    /// Adds the accessibility state attributes, the expanded state and the
    /// click handler.
    fn wire(&mut self, mut element: Stateful<Div>) -> Stateful<Div> {
        if let Some(on) = self.flags.toggled {
            element = element.aria_toggled(if on { Toggled::True } else { Toggled::False });
        }
        if let Some(open) = self.base.expanded {
            element = element.aria_expanded(open);
        }
        if self.flags.selected {
            element = element.aria_selected(true);
        }
        if !self.base.control.disabled
            && let Some(on_click) = self.base.on_click.take()
        {
            element = element.on_click(move |event, window, cx| on_click(event, window, cx));
        }
        element
    }

    /// Lays the content slots out in order inside `element`.
    fn fill_content(&mut self, element: Div, theme: &Theme) -> Div {
        let metrics = &theme.metrics;
        let size = self.base.control.frame.size;
        let disabled = self.base.control.disabled;
        let (_, icon_color) = self.colors(theme);
        let icon_size = px(size.icon(theme));
        let content = std::mem::take(&mut self.content);
        let label = content.label.as_ref().map(Msg::resolve);
        let ghost = label.as_ref().and_then(|current| {
            let reserved: Vec<SharedString> = self.reserve.iter().map(Msg::resolve).collect();
            widest(reserved.iter().chain(std::iter::once(current))).cloned()
        });
        let secondary = if disabled {
            theme.text_disabled
        } else {
            theme.text_secondary
        };
        let dot = self.flags.status.map(|color| {
            div()
                .flex_none()
                .size(px(size.icon(theme) * STATUS_DOT_SHARE))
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

impl Clone for Content {
    /// The element slots (`leading`, `beside`, `aside`) are not cloned: a button
    /// that has one never takes the island path (see `Button::islandable`).
    fn clone(&self) -> Self {
        Self {
            leading: None,
            icon: self.icon.clone(),
            label: self.label.clone(),
            beside: None,
            detail: self.detail.clone(),
            aside: None,
            trailing: self.trailing.clone(),
        }
    }
}

impl Button {
    /// Whether the button can be its own cached view: it reacts to the pointer,
    /// holds no caller element (those cannot be cloned into the island) and
    /// keeps its natural size (a `Row` stretches). A still button gains too:
    /// gpui's own hover style then redraws the island alone.
    fn islandable(&self) -> bool {
        self.content.leading.is_none()
            && self.content.beside.is_none()
            && self.content.aside.is_none()
            && self.shape != ButtonShape::Row
            && !self.base.control.disabled
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if !self.islandable() {
            return self.build(window, cx);
        }
        // A fade frame re-renders this island, not the view that owns the button.
        let id = self.base.control.id.clone();
        let button = std::rc::Rc::new(self);
        island(&id, std::rc::Rc::new(move |_, _| Inline(button.as_ref().clone()).into_any_element()), window, cx)
    }
}

/// A button drawn inline, lazily, so it renders in the island's theme.
#[derive(IntoElement)]
struct Inline(Button);

impl RenderOnce for Inline {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.0.build(window, cx)
    }
}

impl Button {
    /// The button element itself.
    fn build(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        // Before `fill_content` takes the label out of `self.content`.
        self.base.control.name = self.accessible_name();
        let (root, ring) = {
            let theme = cx.theme();
            if self.shape != ButtonShape::Standard {
                self.base.control.frame.shape.radius = Radius::Sm;
            }
            self.base.control.frame.shape.border = Border::Hairline;
            self.base.control.states = self.layers(theme, cx);
            let root = self.root_box(theme);
            (self.fill_content(root, theme), theme.focus_ring)
        };
        debug_assert!(
            self.base.control.name.is_some(),
            "button `{}` has no spoken name",
            self.base.control.id
        );

        // shortcut: not `PressData::root`. `FocusRing::apply` widens the border
        // to `focus_ring_width`, which would thicken every visible button
        // border (1px today). The ring is the same token on the button's own
        // border. Use `root` once FocusRing keeps the shape's border width.
        let element = self
            .base
            .control
            .wire(root, window, cx)
            .focus_visible(move |s| s.border_color(ring));
        let element = self.wire(element);

        let Some(text) = self.base.tooltip.as_ref().map(Msg::resolve) else {
            return element.into_any_element();
        };
        let wrapped = Tooltip::with_id(self.base.control.child_id("tip"), text).child(element);
        if self.shape == ButtonShape::Row {
            div().w_full().child(wrapped).into_any_element()
        } else {
            wrapped.into_any_element()
        }
    }
}

/// Convenience constructor for a [`Button`] with a label.
pub fn button(id: impl Into<ElementId>, label: impl Into<Msg>) -> Button {
    Button::new(id, label)
}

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
