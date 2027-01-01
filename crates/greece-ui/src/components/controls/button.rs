//! Theme-aware button primitive.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    ClickEvent, ElementId, FocusHandle, Hsla, SharedString, Stateful, StyleRefinement, Window, div,
    px,
};

use crate::theme::{Theme, ThemeContextExt as _};

use super::icon::{Icon, IconSource};
use super::style::{StateStyle, apply_state_style};

/// Visual variants for [`Button`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ButtonVariant {
    /// Filled accent button for the primary action.
    #[default]
    Primary,
    /// Neutral surface button.
    Secondary,
    /// Low-emphasis button with no filled background.
    Ghost,
    /// Destructive action button.
    Destructive,
    /// Bordered transparent button.
    Outline,
}

impl ButtonVariant {
    fn state_style(self, theme: &Theme) -> StateStyle {
        let metrics = &theme.metrics;
        let base = StyleRefinement::default()
            .rounded(px(metrics.radius_md))
            .border(px(metrics.border_width))
            .text_size(px(metrics.font_size_md));

        match self {
            Self::Primary => StateStyle::new()
                .default(
                    base.bg(theme.accent)
                        .text_color(theme.accent_foreground)
                        .border_color(theme.accent),
                )
                .hover(
                    StyleRefinement::default()
                        .bg(theme.accent_hover)
                        .border_color(theme.accent_hover),
                )
                .pressed(
                    StyleRefinement::default()
                        .bg(theme.accent_hover)
                        .border_color(theme.accent_hover),
                )
                .disabled(
                    StyleRefinement::default()
                        .bg(theme.surface_hover)
                        .text_color(theme.text_disabled)
                        .border_color(theme.border),
                ),
            Self::Secondary => StateStyle::new()
                .default(
                    base.bg(theme.surface)
                        .text_color(theme.text_primary)
                        .border_color(theme.border),
                )
                .hover(StyleRefinement::default().bg(theme.surface_hover))
                .pressed(StyleRefinement::default().bg(theme.surface_active))
                .disabled(
                    StyleRefinement::default()
                        .bg(theme.surface_hover)
                        .text_color(theme.text_disabled)
                        .border_color(theme.border),
                ),
            Self::Ghost => StateStyle::new()
                .default(
                    base.text_color(theme.text_primary)
                        .border_color(theme.surface.alpha(0.0)),
                )
                .hover(StyleRefinement::default().bg(theme.surface_hover))
                .pressed(StyleRefinement::default().bg(theme.surface_active))
                .disabled(
                    StyleRefinement::default()
                        .text_color(theme.text_disabled)
                        .border_color(theme.surface.alpha(0.0)),
                ),
            Self::Destructive => StateStyle::new()
                .default(
                    base.bg(theme.destructive)
                        .text_color(theme.destructive_foreground)
                        .border_color(theme.destructive),
                )
                .hover(StyleRefinement::default().bg(theme.destructive))
                .pressed(StyleRefinement::default().bg(theme.destructive))
                .disabled(
                    StyleRefinement::default()
                        .bg(theme.surface_hover)
                        .text_color(theme.text_disabled)
                        .border_color(theme.border),
                ),
            Self::Outline => StateStyle::new()
                .default(
                    base.text_color(theme.text_primary)
                        .border_color(theme.border),
                )
                .hover(StyleRefinement::default().bg(theme.surface_hover))
                .pressed(StyleRefinement::default().bg(theme.surface_active))
                .disabled(
                    StyleRefinement::default()
                        .text_color(theme.text_disabled)
                        .border_color(theme.border),
                ),
        }
    }
}

/// A button with a stable identity, accessible role, and theme-driven styling.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    icon: Option<IconSource>,
    variant: ButtonVariant,
    disabled: bool,
    focus_handle: Option<FocusHandle>,
    aria_label: Option<SharedString>,
    style: StateStyle,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut gpui::App)>>,
}

impl Button {
    /// Creates a button with a stable element id and visible label.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            variant: ButtonVariant::default(),
            disabled: false,
            focus_handle: None,
            aria_label: None,
            style: StateStyle::new(),
            on_click: None,
        }
    }

    /// Adds a leading icon.
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Sets the visual variant.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets whether the button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Tracks a caller-owned focus handle.
    pub fn focus_handle(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    /// Overrides the accessible name. Defaults to the visible label.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Adds semantic state styling on top of the active theme.
    pub fn style(mut self, style: impl Into<StateStyle>) -> Self {
        self.style = style.into();
        self
    }

    /// Registers a click handler.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Sets a custom foreground color on all interaction layers.
    pub fn text_color(mut self, color: Hsla) -> Self {
        let layer = StyleRefinement::default().text_color(color);
        self.style = self.style.default(layer);
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _window: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let aria_label = self.aria_label.unwrap_or_else(|| self.label.clone());
        let accessibility_id = self.id.to_string();
        let variant_style = self.variant.state_style(theme);
        let state_style = variant_style.overlay(&self.style);
        let icon_size = px(metrics.font_size_lg);
        let gap = px(metrics.spacing_2);

        let mut element = div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(gap)
            .px(px(metrics.spacing_3))
            .py(px(metrics.spacing_2))
            .min_h(px(metrics.control_height_md))
            .cursor_pointer()
            .role(gpui::Role::Button)
            .aria_label(aria_label);

        if let Some(focus_handle) = &self.focus_handle {
            element = element.track_focus(focus_handle);
        } else if !self.disabled {
            element = element.focusable().tab_stop(true);
        }

        element = apply_state_style(element, &state_style, self.disabled);

        if self.disabled {
            element = element.aria_disabled(true);
        } else if let Some(on_click) = self.on_click {
            element = element.on_click(move |event, window, cx| {
                on_click(event, window, cx);
            });
        }

        if let Some(icon) = self.icon {
            element = element.child(
                Icon::new(icon)
                    .size(icon_size)
                    .color(theme.accent_foreground),
            );
        }

        element.child(self.label)
    }
}

/// Convenience constructor for a primary [`Button`].
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id, label)
}

// Keep the Stateful import part of this module's public signature story: the
// rendered element is a Stateful<Div>, which is what GPUI uses for stable,
// accessible IDs.
#[allow(dead_code)]
fn _stateful_type_hint(_element: Stateful<gpui::Div>) {}
