//! A card of label and value rows.
//!
//! Single responsibility: lay out facts as a titled list of label and value
//! pairs. Layer: `surface`. It is read-only, so it has no states beyond
//! default. Each row is announced as an item of a list, with its label and
//! value read together.
//!
//! ```ignore
//! InfoCard::new("track-info")
//!     .title("greece-details")
//!     .fact(Fact::new("greece-length", Msg::literal("3:42")))
//! ```

use gpui::prelude::*;
use gpui::{App, ElementId, Role, Window, div, px};

use super::child_id;
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// One label and value pair.
#[derive(Clone)]
pub struct Fact {
    label: Msg,
    value: Msg,
}

impl Fact {
    /// Creates a fact. A `&'static str` is an i18n key; a `String` is literal text.
    pub fn new(label: impl Into<Msg>, value: impl Into<Msg>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// A card listing facts.
#[derive(IntoElement)]
pub struct InfoCard {
    id: ElementId,
    title: Option<Msg>,
    facts: Vec<Fact>,
}

impl InfoCard {
    /// Creates an empty card with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: None,
            facts: Vec::new(),
        }
    }

    /// Sets the heading, which is also the accessible name.
    pub fn title(mut self, title: impl Into<Msg>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Adds a fact.
    pub fn fact(mut self, fact: Fact) -> Self {
        self.facts.push(fact);
        self
    }

    /// Adds several facts.
    pub fn facts(mut self, facts: impl IntoIterator<Item = Fact>) -> Self {
        self.facts.extend(facts);
        self
    }
}

impl RenderOnce for InfoCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let title = self.title.as_ref().map(Msg::resolve);
        let mut card = div()
            .id(self.id.clone())
            .accessibility_id(self.id.to_string())
            .role(Role::List)
            .aria_label(
                title
                    .clone()
                    .unwrap_or_else(|| Msg::key("greece-info-card-label").resolve()),
            )
            .flex()
            .flex_col()
            .gap(px(metrics.spacing_2))
            .p(px(metrics.spacing_4))
            .rounded(px(metrics.radius_md))
            .border(px(metrics.border_width))
            .border_color(theme.border)
            .bg(theme.surface)
            .text_size(px(metrics.font_size_md))
            .text_color(theme.text_primary);
        if let Some(title) = title {
            card = card.child(
                div()
                    .text_size(px(metrics.font_size_lg))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(title),
            );
        }
        let count = self.facts.len();
        for (index, fact) in self.facts.into_iter().enumerate() {
            let (label, value) = (fact.label.resolve(), fact.value.resolve());
            card = card.child(
                div()
                    .id(child_id(&self.id, format!("fact-{index}")))
                    .role(Role::ListItem)
                    .aria_label(format!("{label}: {value}"))
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .flex()
                    .flex_row()
                    .justify_between()
                    .gap(px(metrics.spacing_4))
                    .child(div().text_color(theme.text_secondary).child(label))
                    .child(div().min_w_0().child(value)),
            );
        }
        card
    }
}
