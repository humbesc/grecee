//! Rows built only near the viewport.
//!
//! Responsibility: draw a very long list by building only the rows near the
//! viewport, on top of GPUI's `ListState`, and expose it to assistive
//! technology as a list with positions in a set.
//!
//! The caller owns a [`VirtualListState`] (it survives frames) and passes it to
//! a [`VirtualList`] on every render. Row heights may differ: they are measured
//! as rows are built, and `row_height` is only the estimate used for the
//! scroll range of rows not yet seen.
//!
//! ```ignore
//! let state = VirtualListState::new(cx, 100_000).overscan(8);
//! VirtualList::new("songs", &state, "songs-label")
//!     .item(|ix, _window, _cx| Label::new(Msg::literal(format!("Row {ix}"))))
//! ```
//!
//! Keyboard (the list is one tab stop): Up and Down scroll one row, Page Up and
//! Page Down scroll one viewport, Home and End jump to the ends.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, ListAlignment, ListOffset, ListState, Modifiers,
    Pixels, SharedString, Window, div, list, px,
};

use unic_langid::CharacterDirection;

use crate::a11y::{list_container, list_item};
use crate::blocks::visual::FocusRing;
use crate::blocks::{Axis, KeyIntent, TextDir};
use crate::components::scroll::ScrollKey;
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// Rows built beyond each edge of the viewport when `overscan` is not set.
const DEFAULT_OVERSCAN_ROWS: usize = 6;

/// Caller-owned state of a [`VirtualList`]: row count, scroll position and
/// row measurements.
#[derive(Clone, Debug)]
pub struct VirtualListState {
    inner: ListState,
    row_height: Pixels,
    overscan: usize,
}

impl VirtualListState {
    /// State for `count` rows. The row height estimate is the theme's
    /// regular row height.
    pub fn new(cx: &App, count: usize) -> Self {
        let row_height = px(cx.theme().metrics.row_height_md);
        Self::build(count, row_height, DEFAULT_OVERSCAN_ROWS)
    }

    fn build(count: usize, row_height: Pixels, overscan: usize) -> Self {
        let overdraw = row_height * overscan as f32;
        let inner = ListState::new(count, ListAlignment::Top, overdraw)
            .with_uniform_item_height(row_height);
        Self {
            inner,
            row_height,
            overscan,
        }
    }

    /// Sets how many rows are built beyond each edge of the viewport.
    /// Call before the first render: it resets the scroll position.
    pub fn overscan(self, rows: usize) -> Self {
        Self::build(self.inner.item_count(), self.row_height, rows)
    }

    /// Sets the estimated row height. Call before the first render.
    pub fn row_height(self, height: Pixels) -> Self {
        Self::build(self.inner.item_count(), height, self.overscan)
    }

    /// Number of rows.
    pub fn item_count(&self) -> usize {
        self.inner.item_count()
    }

    /// Changes the row count, keeping the scroll position.
    pub fn set_item_count(&self, count: usize) {
        let current = self.inner.item_count();
        if count > current {
            self.inner.splice(current..current, count - current);
        } else if count < current {
            self.inner.splice(count..current, 0);
        }
    }

    /// Scrolls so row `index` is fully visible.
    pub fn scroll_to_item(&self, index: usize) {
        self.inner.scroll_to_reveal_item(index);
    }

    /// The first row at least partly visible.
    pub fn first_visible(&self) -> usize {
        self.inner.logical_scroll_top().item_ix
    }

    /// The underlying GPUI state, for callers that need its full API
    /// (for example to bind a scrollbar).
    pub fn list_state(&self) -> &ListState {
        &self.inner
    }

    fn apply(&self, key: ScrollKey) {
        match target(
            key,
            self.inner.viewport_bounds().size.height,
            self.row_height,
        ) {
            ScrollTarget::By(distance) => self.inner.scroll_by(distance),
            ScrollTarget::Start => self.inner.scroll_to(ListOffset::default()),
            ScrollTarget::End => self.inner.scroll_to_end(),
        }
    }
}

/// Where a [`ScrollKey`] moves the list.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ScrollTarget {
    By(Pixels),
    Start,
    End,
}

/// The text direction of the first requested locale.
fn locale_dir() -> TextDir {
    match crate::i18n::locale_chain().first() {
        Some(l) if l.character_direction() == CharacterDirection::RTL => TextDir::Rtl,
        _ => TextDir::Ltr,
    }
}

/// The list key for a GPUI key name and modifiers. The space bar is not a list key here.
fn list_key(name: &str, mods: Modifiers, dir: TextDir) -> Option<ScrollKey> {
    Some(
        match KeyIntent::from_key(name, mods, Axis::Vertical, dir)? {
            KeyIntent::Prev => ScrollKey::LineBack,
            KeyIntent::Next => ScrollKey::LineForward,
            KeyIntent::PagePrev => ScrollKey::PageBack,
            KeyIntent::PageNext => ScrollKey::PageForward,
            KeyIntent::First => ScrollKey::Start,
            KeyIntent::Last => ScrollKey::End,
            _ => return None,
        },
    )
}

/// Where `key` moves a list. One page is the viewport height minus one row,
/// so one row of context stays.
fn target(key: ScrollKey, viewport: Pixels, row: Pixels) -> ScrollTarget {
    let page = (viewport - row).max(row);
    match key {
        ScrollKey::LineBack => ScrollTarget::By(-row),
        ScrollKey::LineForward => ScrollTarget::By(row),
        ScrollKey::PageBack => ScrollTarget::By(-page),
        ScrollKey::PageForward => ScrollTarget::By(page),
        ScrollKey::Start => ScrollTarget::Start,
        ScrollKey::End => ScrollTarget::End,
    }
}

type ItemFn = dyn Fn(usize, &mut Window, &mut App) -> AnyElement;
type StableIdFn = dyn Fn(usize) -> SharedString;

/// A scrolling list that builds only the rows near the viewport.
#[derive(IntoElement)]
pub struct VirtualList {
    id: ElementId,
    state: VirtualListState,
    label: Msg,
    item: Option<Rc<ItemFn>>,
    stable_id: Option<Rc<StableIdFn>>,
    focus_handle: Option<FocusHandle>,
}

impl VirtualList {
    /// A list named `label` (spoken by screen readers) that shows `state`.
    pub fn new(id: impl Into<ElementId>, state: &VirtualListState, label: impl Into<Msg>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: label.into(),
            item: None,
            stable_id: None,
            focus_handle: None,
        }
    }

    /// Builds row `index`. Called only for rows near the viewport.
    pub fn item<E: IntoElement>(
        mut self,
        build: impl Fn(usize, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.item = Some(Rc::new(move |ix, window, cx| {
            build(ix, window, cx).into_any_element()
        }));
        self
    }

    /// Gives each row an id that follows the data, not the position, so a row
    /// keeps its identity when the list is reordered. Default: the index.
    pub fn stable_id(mut self, id: impl Fn(usize) -> SharedString + 'static) -> Self {
        self.stable_id = Some(Rc::new(id));
        self
    }

    /// Tracks a caller-owned focus handle.
    pub fn focus_handle(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }
}

impl RenderOnce for VirtualList {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let count = self.state.item_count();
        let kind: SharedString = format!("{}", self.id).into();
        let item = self.item;
        let stable_id = self.stable_id;

        let rows = list(self.state.list_state().clone(), move |ix, window, cx| {
            let Some(item) = &item else {
                return div().into_any_element();
            };
            let row = div().w_full().child(item(ix, window, cx));
            let stable = stable_id
                .as_ref()
                .map_or_else(|| SharedString::from(ix.to_string()), |id| id(ix));
            list_item(row, kind.clone(), stable, ix, count).into_any_element()
        })
        .size_full();

        let state = self.state;
        let mut root = list_container(div(), self.id, self.label.resolve(), count)
            .size_full()
            .overflow_hidden()
            .on_key_down(move |event, _window, cx| {
                if let Some(key) = list_key(
                    &event.keystroke.key,
                    event.keystroke.modifiers,
                    locale_dir(),
                ) {
                    state.apply(key);
                    cx.stop_propagation();
                }
            });
        root = FocusRing::apply(root, theme);
        root = match &self.focus_handle {
            Some(handle) => root.track_focus(handle),
            None => root.focusable().tab_stop(true),
        };
        root.child(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_map_to_scroll_targets() {
        let row = px(20.0);
        let viewport = px(200.0);
        let of = |name| {
            target(
                list_key(name, Modifiers::default(), TextDir::Ltr).unwrap(),
                viewport,
                row,
            )
        };
        assert_eq!(of("down"), ScrollTarget::By(row));
        assert_eq!(of("up"), ScrollTarget::By(-row));
        assert_eq!(of("pagedown"), ScrollTarget::By(px(180.0)));
        assert_eq!(of("home"), ScrollTarget::Start);
        assert_eq!(of("end"), ScrollTarget::End);
        let k = |n| list_key(n, Modifiers::default(), TextDir::Ltr);
        assert_eq!(k("x"), None);
        assert_eq!(k("space"), None);
        // Left and Right are not vertical keys, in either direction.
        assert_eq!(list_key("left", Modifiers::default(), TextDir::Rtl), None);
    }

    #[test]
    fn a_page_is_never_smaller_than_a_row() {
        let row = px(20.0);
        assert_eq!(
            target(ScrollKey::PageBack, px(10.0), row),
            ScrollTarget::By(-row)
        );
    }
}
