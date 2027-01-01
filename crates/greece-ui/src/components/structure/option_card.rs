//! A selectable card for choosing one of a few options.
//!
//! Responsibility: draw one card (icon, title, description, a mark when
//! selected) and report a pick. Which card is selected stays with the caller
//! (controlled), as with [`RadioGroup`](crate::RadioGroup).
//!
//! Layer: sits on whatever surface holds it. States: default, hover, pressed,
//! focus-visible, disabled, selected.
//!
//! Keyboard (WAI-ARIA radio): a lone card is a tab stop; Enter or Space picks
//! it. Cards inside an [`OptionCardGroup`] share one tab stop (the selected
//! card, else the first enabled one). Arrows move and pick, wrapping at the
//! ends; Home and End pick the first and last enabled card; Left and Right
//! swap in a right-to-left locale.
//!
//! ```ignore
//! OptionCard::new("round-soft", "demo-soft", selected == 0)
//!     .description("demo-soft-hint")
//!     .in_set(1, 3)
//!     .on_select(|_window, _cx| { /* store 0 */ });
//! ```

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    App, ElementId, FocusHandle, KeyDownEvent, Modifiers, Role, SharedString, StyleRefinement,
    Window, div, px,
};

use crate::Block;
use crate::blocks::behavior::TabStop as RovingStop;
use crate::blocks::levels::TabStop;
use crate::blocks::prelude::*;
use crate::components::style::StateStyle;
use crate::components::{Icon, IconSource};
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

/// The mark shown on the selected card: a glyph, so it takes the text color.
const CHECK_MARK: &str = "\u{2713}";

/// Callback run when the card is picked.
type OnSelect = Rc<dyn Fn(&mut Window, &mut App)>;

/// A controlled, selectable card.
#[derive(IntoElement, Block)]
#[block(level = Chosen)]
pub struct OptionCard {
    base: ChosenData,
    title: Msg,
    description: Option<Msg>,
    icon: Option<IconSource>,
}

impl OptionCard {
    /// Creates a card with a stable id, a title and a controlled selected state.
    /// A `&'static str` title is an i18n key.
    pub fn new(id: impl Into<ElementId>, title: impl Into<Msg>, selected: bool) -> Self {
        let mut base = ChosenData::new(ControlData::new(id, Role::RadioButton));
        base.mark.state = selected.into();
        Self {
            base,
            title: title.into(),
            description: None,
            icon: None,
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
        self.base.position = Some((position, size));
        self
    }

    /// Called when the user picks this card while it is not selected.
    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.base.on_change = Some(Rc::new(move |next, window, cx| {
            if next == Tri::On {
                handler(window, cx);
            }
        }));
        self
    }
}

impl OptionCard {
    /// The per-state look of the card.
    fn state_style(&self, theme: &Theme) -> StateStyle {
        let metrics = &theme.metrics;
        let selected = self.base.mark.state == Tri::On;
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
            .overlay(&self.base.press.control.states)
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
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = &cx.theme().clone();
        let metrics = &theme.metrics;
        let selected = self.base.mark.state == Tri::On;
        let disabled = self.base.press.control.disabled;
        let title = self.title.resolve();
        let states = self.state_style(theme);
        let control = &mut self.base.press.control;
        control.states = states;
        control.name.get_or_insert_with(|| Msg::literal(title.clone()));

        let base = div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(metrics.spacing_1))
            .p(px(metrics.spacing_3))
            .cursor_pointer();
        let description = self.description.as_ref().map(Msg::resolve);
        let card = add_content(
            base,
            self.icon,
            title,
            self.description,
            selected,
            disabled,
            theme,
        );
        // shortcut: `ChosenData::root` cannot set `aria_description`, so the
        // click and state wiring is repeated here; fold back when it can.
        let (mark, position) = (self.base.mark, self.base.position);
        if let Some(on_change) = self.base.on_change.take() {
            let next = mark.state.next();
            self.base.press.on_click = Some(Rc::new(move |_, window, cx| on_change(next, window, cx)));
        }
        self.base.press.root_with(card, window, cx, |element, _| {
            let mut element = mark.wire(element);
            if let Some((index, of)) = position {
                element = element.aria_position_in_set(index).aria_size_of_set(of);
            }
            match description {
                Some(text) => element.aria_description(text),
                None => element,
            }
        })
    }
}

/// Callback that receives the index of the newly picked card.
type OnPick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A controlled group of [`OptionCard`]s, of which at most one is selected.
///
/// The group sets each card's selected state, position and focus handle, and
/// replaces the card's own `on_select` with `on_change`.
#[derive(IntoElement, Block)]
#[block(level = Control)]
pub struct OptionCardGroup {
    base: ControlData,
    selected: Option<usize>,
    cards: Vec<OptionCard>,
    on_change: Option<OnPick>,
}

impl OptionCardGroup {
    /// Creates an empty group. `selected` is the index of the chosen card.
    pub fn new(id: impl Into<ElementId>, selected: Option<usize>) -> Self {
        // The group is a container, not a tab stop: no ring, no focus of its own.
        let mut base = ControlData::new(id, Role::RadioGroup);
        base.frame.layer = Layer::Clear;
        base.ring = false;
        base.tab_stop = TabStop::Skip;
        base.frame.shape = Shape::new(Radius::None, Border::None);
        Self { base, selected, cards: Vec::new(), on_change: None }
    }

    /// Adds a card.
    pub fn card(mut self, card: OptionCard) -> Self {
        self.cards.push(card);
        self
    }

    /// Names the group for assistive technology.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.base.name = Some(label.into());
        self
    }

    /// Reports the index of the card the user picked.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for OptionCardGroup {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let gap = cx.theme().metrics.spacing_3;
        let count = self.cards.len();
        let group_off = self.base.disabled;
        let enabled: Rc<Vec<bool>> = Rc::new(
            self.cards
                .iter()
                .map(|c| !(c.base.press.control.disabled || group_off))
                .collect(),
        );
        let roving = Roving {
            id: ElementId::NamedChild(Arc::new(self.base.id.clone()), "roving".into()),
            len: count,
            axis: Axis::Both,
            mode: RovingMode::Handles,
            edge: Edge::Wrap,
            follow: true,
            typeahead: false,
        };
        let state = roving.state(window, cx);
        // The element registers the handle's own tab flag, so keep the updated copies.
        let handles: Rc<Vec<FocusHandle>> = Rc::new(
            (0..count)
                .filter_map(|i| {
                    let own = roving.tab_stop(i, self.selected, &enabled) == RovingStop::Own;
                    state.read(cx).handle(i).map(|h| h.clone().tab_stop(own))
                })
                .collect(),
        );
        debug_assert!(
            self.base.name.is_some(),
            "option card group `{}` has no spoken name",
            self.base.id
        );
        let mut root = self.base.wire(
            div().flex().flex_row().flex_wrap().gap(px(gap)),
            window,
            cx,
        );
        if let Some(on_change) = self.on_change.clone() {
            let (selected, enabled, handles) = (self.selected, enabled.clone(), handles.clone());
            root = root.on_key_down(move |event: &KeyDownEvent, window, cx| {
                let current = handles
                    .iter()
                    .position(|h| h.is_focused(window))
                    .or(selected)
                    .unwrap_or(0);
                let next = roving.target(
                    &event.keystroke.key,
                    Modifiers::default(),
                    Some(current),
                    &enabled,
                    TextDir::locale(),
                );
                if let Some(next) = next.filter(|&n| n != current) {
                    window.focus(&handles[next], cx);
                    on_change(next, window, cx);
                    cx.stop_propagation();
                }
            });
        }
        let selected = self.selected;
        root.children(self.cards.into_iter().enumerate().map(|(i, mut card)| {
            card.base.mark.state = (selected == Some(i)).into();
            card.base.position = Some((i + 1, count));
            card.base.press.control.disabled = !enabled[i];
            card.base.press.control.focus = Some(handles[i].clone());
            card.base.on_change = self.on_change.clone().map(|on_change| {
                Rc::new(move |next: Tri, window: &mut Window, cx: &mut App| {
                    if next == Tri::On {
                        on_change(i, window, cx);
                    }
                }) as Rc<dyn Fn(Tri, &mut Window, &mut App)>
            });
            card
        }))
    }
}
