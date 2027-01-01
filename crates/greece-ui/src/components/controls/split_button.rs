//! An action plus a chevron that opens a menu, drawn as one capsule.
//!
//! Responsibility: lay two [`Button`]s side by side with a divider and
//! square inner corners, and wire the action and menu callbacks. It does not
//! own or draw the menu: `on_menu` lets the caller open one.
//!
//! Layer: `control` (plan 7.3), as its two buttons.
//!
//! Keyboard: Tab moves between the action and the menu button. Enter and
//! Space activate the focused half. The menu half announces `expanded`.
//!
//! ```ignore
//! SplitButton::new("save", Msg::key("app-save"))
//!     .on_click(|_, _, _| save())
//!     .on_menu(|_, _, _| open_save_menu())
//!     .expanded(false);
//! ```

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, ElementId, FocusHandle, Pixels, Role, SharedString, StyleRefinement, Window,
    div, px,
};

use super::button::{Button, ButtonSize, ButtonVariant};
use crate::components::{IconSource, StateStyle};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// The down-pointing triangle drawn when no menu icon is given. A glyph of
/// the type, not a size or a color.
const CHEVRON: &str = "\u{25BE}";

type Handler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// An action button joined to a menu button.
#[derive(IntoElement)]
pub struct SplitButton {
    id: ElementId,
    label: Msg,
    icon: Option<IconSource>,
    menu_icon: Option<IconSource>,
    menu_label: Msg,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: bool,
    expanded: bool,
    focus_handle: Option<FocusHandle>,
    aria_label: Option<SharedString>,
    on_click: Option<Handler>,
    on_menu: Option<Handler>,
}

impl SplitButton {
    /// Creates a split button with a label for the action half.
    pub fn new(id: impl Into<ElementId>, label: impl Into<Msg>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            menu_icon: None,
            menu_label: Msg::key("greece-split-button-menu"),
            variant: ButtonVariant::default(),
            size: ButtonSize::default(),
            disabled: false,
            expanded: false,
            focus_handle: None,
            aria_label: None,
            on_click: None,
            on_menu: None,
        }
    }

    /// Adds an icon to the action half.
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Replaces the default chevron glyph of the menu half.
    pub fn menu_icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.menu_icon = Some(icon.into());
        self
    }

    /// Sets the accessible name of the menu half.
    pub fn menu_label(mut self, label: impl Into<Msg>) -> Self {
        self.menu_label = label.into();
        self
    }

    /// Sets the visual variant of both halves.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the size of both halves.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Sets whether both halves are disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Announces whether the menu is open.
    pub fn expanded(mut self, open: bool) -> Self {
        self.expanded = open;
        self
    }

    /// Tracks a caller-owned focus handle on the action half.
    pub fn focus_handle(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    /// Overrides the accessible name of the action half.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Registers the action handler.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Registers the handler that opens the menu.
    pub fn on_menu(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_menu = Some(Rc::new(handler));
        self
    }
}

/// Square corners on the side that touches the other half.
fn flat(left: bool, right: bool) -> StateStyle {
    let mut edge = StyleRefinement::default();
    if left {
        edge = edge.rounded_tl(Pixels::ZERO).rounded_bl(Pixels::ZERO);
    }
    if right {
        edge = edge.rounded_tr(Pixels::ZERO).rounded_br(Pixels::ZERO);
    }
    StateStyle::new().default(edge)
}

impl RenderOnce for SplitButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let parent = Arc::new(self.id.clone());
        let name = self
            .aria_label
            .clone()
            .unwrap_or_else(|| self.label.resolve());
        let mut action = Button::bare(ElementId::NamedChild(parent.clone(), "action".into()))
            .label(self.label)
            .variant(self.variant)
            .size(self.size)
            .disabled(self.disabled)
            .style(flat(false, true))
            .when_some(self.icon, |b, icon| b.icon(icon))
            .when_some(self.aria_label, |b, label| b.aria_label(label))
            .when_some(self.focus_handle, |b, handle| b.focus_handle(&handle));
        if let Some(handler) = self.on_click {
            action = action.on_click(move |e, w, c| handler(e, w, c));
        }
        let mut menu = Button::bare(ElementId::NamedChild(parent, "menu".into()))
            .variant(self.variant)
            .size(self.size)
            .disabled(self.disabled)
            .expanded(self.expanded)
            .aria_label(self.menu_label.resolve())
            .style(flat(true, false));
        menu = match self.menu_icon {
            Some(icon) => menu.icon(icon),
            None => menu.label(Msg::literal(CHEVRON)),
        };
        if let Some(handler) = self.on_menu {
            menu = menu.on_click(move |e, w, c| handler(e, w, c));
        }

        let accessibility_id = self.id.to_string();
        div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .role(Role::Group)
            .aria_label(name)
            .flex()
            .flex_row()
            .items_stretch()
            .child(action)
            .child(
                div()
                    .flex_none()
                    .w(px(theme.metrics.border_width))
                    .bg(self.variant.divider(theme)),
            )
            .child(menu)
    }
}
