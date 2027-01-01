//! The status board: every catalogue entry with its status, and a search box.

use greece::gpui::{
    Context, IntoElement, ParentElement, Render, SharedString,
    Styled, Window, div, px,
};
use greece::ui::blocks::Control as _;
use greece::{Msg, ScrollArea, TextInput, ThemeContextExt as _};

use crate::catalog::{self, Status};

/// State of the overview screen: the search text.
#[derive(Default)]
pub struct Overview {
    query: SharedString,
}

impl Overview {
    /// Stores the search text and redraws.
    pub fn set_query(&mut self, query: String, cx: &mut Context<Self>) {
        self.query = query.into();
        cx.notify();
    }
}

impl Render for Overview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = catalog::all();
        let total = entries.len();
        let done = entries.iter().filter(|e| e.status == Status::Done).count();
        let needle = self.query.to_lowercase();
        let rows: Vec<_> = entries
            .into_iter()
            .filter(|entry| needle.is_empty() || entry.name.to_lowercase().contains(&needle))
            .collect();

        let entity = cx.entity();
        let theme = cx.theme().clone();
        let metrics = &theme.metrics;
        let search = TextInput::new("gallery-search", self.query.clone())
            .placeholder(Msg::key("gallery-search").resolve())
            .aria_label(Msg::key("gallery-search").resolve())
            .on_change(move |value, _window, cx| {
                entity.update(cx, |this, cx| this.set_query(value, cx));
            });

        let cell = |text: SharedString, width: f32| {
            div()
                .w(px(width))
                .text_color(theme.text_primary)
                .child(text)
        };
        let header = div()
            .flex()
            .flex_row()
            .text_color(theme.text_secondary)
            .child(cell(Msg::key("gallery-column-component").resolve(), 200.0))
            .child(cell(Msg::key("gallery-column-group").resolve(), 160.0))
            .child(cell(Msg::key("gallery-column-status").resolve(), 120.0))
            .child(cell(Msg::key("gallery-column-owner").resolve(), 80.0));

        let body = if rows.is_empty() {
            div().child(Msg::key("gallery-no-results").resolve())
        } else {
            div()
                .flex()
                .flex_col()
                .children(rows.into_iter().map(|entry| {
                    div()
                        .flex()
                        .flex_row()
                        .child(cell(entry.name.into(), 200.0))
                        .child(cell(entry.group.title().resolve(), 160.0))
                        .child(cell(Msg::key(entry.status.key()).resolve(), 120.0))
                        .child(cell(entry.agent.to_string().into(), 80.0))
                }))
        };

        let content = div()
            .flex()
            .flex_col()
            .gap(px(metrics.spacing_3))
            .p(px(metrics.spacing_4))
            .child(
                div()
                    .text_size(px(metrics.font_size_title))
                    .child(Msg::key("gallery-title").resolve()),
            )
            .child(
                div().text_color(theme.text_secondary).child(
                    Msg::key("gallery-summary")
                        .arg("done", done as u64)
                        .arg("total", total as u64)
                        .resolve(),
                ),
            )
            .child(search)
            .child(header)
            .child(body);
        ScrollArea::new("gallery-overview")
            .size_full()
            .bg(theme.background)
            .text_color(theme.text_primary)
            .child(content)
    }
}
