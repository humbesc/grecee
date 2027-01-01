//! Group headings of the [`NavBar`](super::NavBar), plain or collapsible.
//!
//! Responsibility: draw a group heading and, when the caller opts in, make
//! it a disclosure button (chevron, `aria-expanded`, Enter or Space).
//! State is controlled by the caller (see `NavBar::folded_groups`).

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, ClickEvent, KeyDownEvent, Role, StyleRefinement, Window, div, px, transparent_black};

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

/// Up and Down move focus between the bar's tab stops.
pub(super) fn arrow_keys(event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    match event.keystroke.key.as_str() {
        "down" => {
            window.focus_next(cx);
            cx.stop_propagation();
        }
        "up" => {
            window.focus_prev(cx);
            cx.stop_propagation();
        }
        _ => {}
    }
}

/// The heading above group `index`: text, or a toggle button when foldable.
pub(super) fn group_heading(
    label: Msg,
    index: usize,
    fold: &GroupFold,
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
    div()
        .on_key_down(arrow_keys)
        .child(data.root(window, cx))
        .into_any_element()
}
