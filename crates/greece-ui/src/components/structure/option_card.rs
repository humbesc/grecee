//! A selectable card for choosing one of a few options.
//!
//! Responsibility: draw one card (icon, title, description, a mark when
//! selected) and report a pick. Which card is selected stays with the caller
//! (controlled), as with [`RadioGroup`](crate::RadioGroup).
//!
//! Layer: sits on whatever surface holds it. States: default, hover, pressed,
//! focus-visible, disabled, selected.
//!
//! Keyboard (WAI-ARIA radio): each card is a tab stop; Enter or Space picks
//! the focused card. shortcut: no arrow-key roving between cards, add an
//! option group when a settings page needs a single tab stop.
//!
//! ```ignore
//! OptionCard::new("round-soft", "demo-soft", selected == 0)
//!     .description("demo-soft-hint")
//!     .in_set(1, 3)
//!     .on_select(|_window, _cx| { /* store 0 */ });
//! ```

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, ElementId, FocusHandle, Role, SharedString, StyleRefinement, Toggled, Window, div, px,
};

use crate::components::style::{StateStyle, apply_state_style};
use crate::components::{Icon, IconSource};
use crate::interactive::{Interaction, interactive, props};
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

/// The mark shown on the selected card: a glyph, so it takes the text color.
const CHECK_MARK: &str = "\u{2713}";

/// Callback run when the card is picked.
type OnSelect = Rc<dyn Fn(&mut Window, &mut App)>;

/// A controlled, selectable card.
#[derive(IntoElement)]
pub struct OptionCard {
    id: ElementId,
    selected: bool,
    title: Msg,
    description: Option<Msg>,
    icon: Option<IconSource>,
    position: Option<(usize, usize)>,
    disabled: bool,
    aria_label: Option<Msg>,
    focus_handle: Option<FocusHandle>,
    style: StateStyle,
    on_select: Option<OnSelect>,
}

impl OptionCard {
    /// Creates a card with a stable id, a title and a controlled selected state.
    /// A `&'static str` title is an i18n key.
    pub fn new(id: impl Into<ElementId>, title: impl Into<Msg>, selected: bool) -> Self {
        Self {
            id: id.into(),
            selected,
            title: title.into(),
            description: None,
            icon: None,
            position: None,
            disabled: false,
            aria_label: None,
            focus_handle: None,
            style: StateStyle::new(),
            on_select: None,
        }
    }

    /// Sets the line under the title.
    pub fn description(mut self, description: impl Into<Msg>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Adds an icon above the title.
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Announces the card as item `position` of `size` (both 1-based).
    pub fn in_set(mut self, position: usize, size: usize) -> Self {
        self.position = Some((position, size));
        self
    }

    props!();

    /// Called when the user picks this card while it is not selected.
    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl OptionCard {
    /// The per-state look of the card.
    fn state_style(&self, theme: &Theme) -> StateStyle {
        let metrics = &theme.metrics;
        let selected = self.selected;
        StateStyle::new()
            .default(
                StyleRefinement::default()
                    .rounded(px(metrics.radius_md))
                    .border(px(metrics.border_width))
                    .border_color(if selected { theme.accent } else { theme.border })
                    .bg(if selected {
                        theme.surface_active
                    } else {
                        theme.surface
                    })
                    .text_color(theme.text_primary),
            )
            .hover(StyleRefinement::default().bg(theme.surface_hover))
            .pressed(StyleRefinement::default().bg(theme.surface_active))
            .disabled(
                StyleRefinement::default()
                    .bg(theme.surface_hover)
                    .text_color(theme.text_disabled),
            )
            .overlay(&self.style)
    }
}

/// Adds the icon, title, description and selected mark to the card.
fn add_content<E: ParentElement + Styled>(
    mut card: E,
    icon: Option<IconSource>,
    title: SharedString,
    description: Option<Msg>,
    selected: bool,
    disabled: bool,
    theme: &Theme,
) -> E {
    let metrics = &theme.metrics;
    let muted = if disabled {
        theme.text_disabled
    } else {
        theme.text_secondary
    };
    if let Some(icon) = icon {
        card = card.child(Icon::new(icon).size(px(metrics.font_size_xl)).color(
            if selected && !disabled {
                theme.accent
            } else {
                muted
            },
        ));
    }
    card = card.child(div().text_size(px(metrics.font_size_md)).child(title));
    if let Some(description) = description {
        card = card.child(
            div()
                .text_size(px(metrics.font_size_sm))
                .text_color(muted)
                .child(description.resolve()),
        );
    }
    if selected {
        card = card.child(
            div()
                .absolute()
                .top(px(metrics.spacing_2))
                .right(px(metrics.spacing_2))
                .text_size(px(metrics.font_size_sm))
                .text_color(if disabled {
                    theme.text_disabled
                } else {
                    theme.accent
                })
                .child(CHECK_MARK),
        );
    }
    card
}

impl RenderOnce for OptionCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let (selected, disabled) = (self.selected, self.disabled);
        let title = self.title.resolve();
        let style = self.state_style(theme);
        let name = self.aria_label.as_ref().map_or_else(|| title.clone(), Msg::resolve);

        let mut card = interactive(
            div()
                .relative()
                .flex()
                .flex_col()
                .gap(px(metrics.spacing_1))
                .p(px(metrics.spacing_3))
                .cursor_pointer(),
            Interaction {
                id: self.id,
                role: Role::RadioButton,
                label: name,
                disabled,
                focus: self.focus_handle,
                focusable: true,
            },
        )
        .aria_toggled(Toggled::from(selected))
        .focus_visible(|s| s.border_color(theme.border_focused));
        if let Some((position, size)) = self.position {
            card = card.aria_position_in_set(position).aria_size_of_set(size);
        }
        if let Some(description) = &self.description {
            card = card.aria_description(description.resolve());
        }
        card = apply_state_style(card, &style, disabled);

        if !disabled
            && !selected
            && let Some(on_select) = self.on_select
        {
            card = card.on_click(move |_, window, cx| on_select(window, cx));
        }

        add_content(
            card,
            self.icon,
            title,
            self.description,
            selected,
            disabled,
            theme,
        )
    }
}
