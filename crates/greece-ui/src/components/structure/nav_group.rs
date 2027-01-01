//! Group headings of the [`NavBar`](super::NavBar), plain or collapsible.
//!
//! Responsibility: draw a group heading and, when the caller opts in, make
//! it a disclosure button (chevron, `aria-expanded`, Enter or Space). Headings and items share one
//! [`Roving`] set in the bar: one tab stop, Up and Down (and Home and End) move.
//! State is controlled by the caller (see `NavBar::folded_groups`).

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, FocusHandle, KeyDownEvent, Role, StyleRefinement, Window, div, px,
    transparent_black,
};
use unic_langid::CharacterDirection;

use crate::blocks::prelude::*;
use crate::components::style::StateStyle;
use crate::msg::Msg;
use crate::theme::Theme;

const CHEVRON_OPEN: &str = "\u{25be}";
const CHEVRON_CLOSED: &str = "\u{25b8}";

type Toggle = Rc<dyn Fn(usize, bool, &mut Window, &mut App)>;

/// Whether headings fold, which groups are folded, and who hears about it.
#[derive(Clone, Default)]
pub(super) struct GroupFold {
    pub collapsible: bool,
    pub folded: Vec<usize>,
    pub on_toggle: Option<Toggle>,
}

impl GroupFold {
    /// True when group `index` is collapsible and currently folded.
    pub fn is_folded(&self, index: usize) -> bool {
        self.collapsible && self.folded.contains(&index)
    }
}

/// The text direction of the first requested locale.
fn locale_dir() -> TextDir {
    match crate::i18n::locale_chain().first() {
        Some(l) if l.character_direction() == CharacterDirection::RTL => TextDir::Rtl,
        _ => TextDir::Ltr,
    }
}

/// Up, Down, Home and End move focus between the bar's entries (headings and
/// items), one tab stop for the whole set.
pub(super) fn roving_keys(
    roving: Roving,
    handles: Rc<Vec<FocusHandle>>,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        // Page Up and Page Down are not bar keys.
        if matches!(event.keystroke.key.as_str(), "pageup" | "pagedown") {
            return;
        }
        let Some(pos) = handles.iter().position(|h| h.is_focused(window)) else {
            return;
        };
        let enabled = vec![true; handles.len()];
        if let Some(target) = roving.on_key(event, Some(pos), &enabled, locale_dir())
            && let Some(handle) = handles.get(target)
        {
            window.focus(handle, cx);
            cx.stop_propagation();
        }
    }
}

/// The heading above group `index`: text, or a toggle button when foldable.
pub(super) fn group_heading(
    label: Msg,
    index: usize,
    fold: &GroupFold,
    focus: Option<FocusHandle>,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> gpui::AnyElement {
    let metrics = &theme.metrics;
    let base = div()
        .flex()
        .items_center()
        .gap(px(metrics.spacing_1))
        .px(px(metrics.spacing_3))
        .pt(px(metrics.spacing_3))
        .pb(px(metrics.spacing_1))
        .text_size(px(metrics.font_size_xs))
        .text_color(theme.text_secondary);
    if !fold.collapsible {
        return base.child(label.resolve()).into_any_element();
    }
    let folded = fold.is_folded(index);
    let name = label.resolve();
    let mut control = ControlData::new(format!("greece-nav-group-{index}"), Role::Button);
    control.focus = focus;
    // A heading has no surface of its own: clear the level's default fill.
    control.states = StateStyle::new()
        .default(
            StyleRefinement::default()
                .bg(transparent_black())
                .border(px(metrics.border_width))
                .gap(px(metrics.spacing_1))
                .px(px(metrics.spacing_3))
                .pt(px(metrics.spacing_3))
                .pb(px(metrics.spacing_1))
                .text_size(px(metrics.font_size_xs))
                .text_color(theme.text_secondary),
        )
        .hover(StyleRefinement::default().text_color(theme.text_primary));
    let mut data = RowData::new(control, Msg::literal(name));
    data.leading = Some(
        div()
            .child(if folded { CHEVRON_CLOSED } else { CHEVRON_OPEN })
            .into_any_element(),
    );
    data.press.expanded = Some(!folded);
    if let Some(on_toggle) = fold.on_toggle.clone() {
        data.press.on_click = Some(Rc::new(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            on_toggle(index, folded, window, cx)
        }));
    }
    data.root(window, cx)
}
