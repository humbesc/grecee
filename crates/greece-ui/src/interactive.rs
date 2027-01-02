//! Shared wiring of an interactive control.
//!
//! Responsibility: attach identity, role, accessible name, focus and the
//! disabled flag to a control's root element, once, so `Button`,
//! `IconButton`, `Checkbox`, `Switch` and `TextInput` do not each repeat it.
//! Click, change and toggle handlers stay in each component because their
//! signatures differ.

use gpui::prelude::*;
use gpui::{
    App, Div, ElementId, FocusHandle, HoverListenerMode, Role, SharedString, Stateful, Window,
};

/// What [`interactive`] wires onto a control's root element.
pub(crate) struct Interaction {
    /// Stable element id. Also used as the accessibility id.
    pub id: ElementId,
    /// Accessibility role.
    pub role: Role,
    /// Accessible name, already resolved.
    pub label: SharedString,
    /// Whether the control is disabled.
    pub disabled: bool,
    /// Caller-owned focus handle, if any.
    pub focus: Option<FocusHandle>,
    /// Whether the control is a tab stop when no focus handle was given.
    /// `false` for parts that must not take focus themselves.
    pub focusable: bool,
}

/// Applies id, accessibility id, role, aria label, focus or tab stop, and
/// `aria_disabled` to `base`.
pub(crate) fn interactive(base: Div, interaction: Interaction) -> Stateful<Div> {
    let Interaction {
        id,
        role,
        label,
        disabled,
        focus,
        focusable,
    } = interaction;
    let accessibility_id = id.to_string();
    let mut element = base.id(id).accessibility_id(accessibility_id).aria_label(label);
    // gpui asserts that `GenericContainer` has no effect (it is filtered out of
    // the a11y tree), so it means "no role override" and is never set.
    if role != Role::GenericContainer {
        element = element.role(role);
    }

    if let Some(handle) = &focus {
        element = element.track_focus(handle);
    } else if focusable && !disabled {
        element = element.focusable().tab_stop(true);
    }

    if disabled {
        element = element.aria_disabled(true);
    }
    element
}

/// Installs the ONE gpui hover listener of an element. gpui allows one per
/// element, so every hover subscriber goes through the caller's closure.
pub(crate) fn with_hover(
    element: Stateful<Div>,
    mode: HoverListenerMode,
    handler: impl Fn(bool, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    element
        .hover_listener_mode(mode)
        .on_hover(move |hovered, window, cx| handler(*hovered, window, cx))
}
