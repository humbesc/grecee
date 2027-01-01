//! A horizontal run of items with previous and next buttons.
//!
//! Responsibility: lay items out in one row that scrolls sideways, and offer
//! buttons (and the arrow keys) that move the row one page at a time.
//!
//! Items keep their own size. The row fades at an edge while more items are
//! hidden there, and a button is disabled when its edge is reached. The
//! region is a labelled group. The buttons are named by messages.
//!
//! Keyboard: Left and Right move one page while focus is inside the carousel.
//! Tab reaches the two buttons and then the items.
//!
//! ```ignore
//! Carousel::new("albums").label("albums-label").children(cards)
//! ```
//!
//! shortcut: a page jumps at once, also when motion is allowed. Upgrade to
//! `SmoothScroll` when the scroll group lands it.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ElementId, Pixels, Point, Role, ScrollHandle, SharedString, Window, div,
    point, px,
};

use crate::components::list::edge_fade::{EdgeFade, FadeEdge};
use crate::components::scroll::ScrollKey;
use crate::interactive::{Interaction, interactive};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// The glyphs on the two buttons. Symbols, so they are not translated.
const PREVIOUS_GLYPH: &str = "\u{2039}";
const NEXT_GLYPH: &str = "\u{203A}";

/// Share of the visible width one page moves. The rest stays as context.
/// Smaller than the scroll group's `PAGE_SHARE` (0.9) on purpose: the edge
/// fades hide part of each end of the strip, so more old view must stay.
const PAGE_FRACTION: f32 = 0.8;

/// Direction of a page move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Previous,
    Next,
}

/// The horizontal offset after one page in `direction`, kept inside the
/// scrollable range. `offset` is zero or negative, `max` zero or positive.
fn paged_offset(offset: Pixels, max: Pixels, viewport: Pixels, direction: Direction) -> Pixels {
    let page = viewport * PAGE_FRACTION;
    let target = match direction {
        Direction::Previous => offset + page,
        Direction::Next => offset - page,
    };
    target.clamp(-max, Pixels::ZERO)
}

/// Moves the handle one page.
fn page(handle: &ScrollHandle, direction: Direction) {
    let offset: Point<Pixels> = handle.offset();
    let x = paged_offset(
        offset.x,
        handle.max_offset().x,
        handle.bounds().size.width,
        direction,
    );
    handle.set_offset(point(x, offset.y));
}

/// A row of items with previous and next buttons.
#[derive(IntoElement)]
pub struct Carousel {
    id: ElementId,
    label: Msg,
    gap: Option<Pixels>,
    handle: Option<ScrollHandle>,
    items: Vec<AnyElement>,
}

impl Carousel {
    /// A carousel with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: Msg::key("greece-carousel-label"),
            gap: None,
            handle: None,
            items: Vec::new(),
        }
    }

    /// The name screen readers speak for the region.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = label.into();
        self
    }

    /// Space between items. Default: the theme's third spacing step.
    pub fn gap(mut self, gap: Pixels) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Uses a caller-owned scroll handle, to read or set the position.
    pub fn handle(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }
}

impl ParentElement for Carousel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.items.extend(elements);
    }
}

impl RenderOnce for Carousel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let handle = match self.handle {
            Some(handle) => handle,
            None => window
                .use_keyed_state(self.id.clone(), cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone(),
        };
        if handle.bounds().size.width == Pixels::ZERO {
            // Sizes are known only after the first layout: draw once more.
            window.request_animation_frame();
        }

        let theme = cx.theme();
        let metrics = &theme.metrics;
        let gap = self.gap.unwrap_or(px(metrics.spacing_3));
        let has_previous = EdgeFade::has_more(FadeEdge::Left, &handle);
        let has_next = EdgeFade::has_more(FadeEdge::Right, &handle);
        let key_handle = handle.clone();

        let strip = div()
            .id(SharedString::from(format!("{}-strip", self.id)))
            .flex()
            .flex_row()
            .flex_1()
            .min_w_0()
            .gap(gap)
            .overflow_x_scroll()
            .track_scroll(&handle)
            .children(self.items);

        let viewport = div()
            .relative()
            .flex_1()
            .min_w_0()
            .child(strip)
            .child(EdgeFade::new(FadeEdge::Left).scroll(&handle))
            .child(EdgeFade::new(FadeEdge::Right).scroll(&handle));

        let previous_handle = handle.clone();
        let next_handle = handle;
        div()
            .id(self.id.clone())
            .accessibility_id(self.id.to_string())
            .role(Role::Group)
            .aria_label(self.label.resolve())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_2))
            .on_key_down(move |event, _window, cx| {
                let direction = match ScrollKey::horizontal(&event.keystroke.key) {
                    Some(ScrollKey::LineBack) => Direction::Previous,
                    Some(ScrollKey::LineForward) => Direction::Next,
                    _ => return,
                };
                page(&key_handle, direction);
                cx.stop_propagation();
            })
            .child(NavButton::new(
                format!("{}-previous", self.id),
                PREVIOUS_GLYPH,
                "greece-carousel-previous",
                !has_previous,
                move |_window, _cx| page(&previous_handle, Direction::Previous),
            ))
            .child(viewport)
            .child(NavButton::new(
                format!("{}-next", self.id),
                NEXT_GLYPH,
                "greece-carousel-next",
                !has_next,
                move |_window, _cx| page(&next_handle, Direction::Next),
            ))
    }
}

type PressFn = Box<dyn Fn(&mut Window, &mut App)>;

/// One of the two round buttons beside the row.
#[derive(IntoElement)]
struct NavButton {
    id: SharedString,
    glyph: &'static str,
    label: Msg,
    disabled: bool,
    on_press: PressFn,
}

impl NavButton {
    fn new(
        id: String,
        glyph: &'static str,
        label: &'static str,
        disabled: bool,
        on_press: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            glyph,
            label: Msg::key(label),
            disabled,
            on_press: Box::new(on_press),
        }
    }
}

impl RenderOnce for NavButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let size = px(metrics.control_height_sm);
        let color = if self.disabled {
            theme.text_disabled
        } else {
            theme.text_primary
        };
        let hover = theme.row_hover;
        let pressed = theme.row_active;
        let focus = theme.focus_ring;
        let disabled = self.disabled;
        let on_press = self.on_press;

        let mut button = interactive(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(size)
                .rounded(px(metrics.radius_full))
                .border(px(metrics.border_width))
                .border_color(gpui::transparent_black())
                .text_size(px(metrics.font_size_lg))
                .text_color(color)
                .child(self.glyph),
            Interaction {
                id: self.id.into(),
                role: Role::Button,
                label: self.label.resolve(),
                disabled,
                focus: None,
                focusable: true,
            },
        )
        .focus_visible(move |style| style.border_color(focus));
        if !disabled {
            button = button
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .active(move |style| style.bg(pressed))
                .on_click(move |_, window, cx| on_press(window, cx));
        }
        button
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_moves_a_page_and_stops_at_the_end() {
        let (max, view) = (px(1000.0), px(500.0));
        assert_eq!(
            paged_offset(px(0.0), max, view, Direction::Next),
            px(-400.0)
        );
        assert_eq!(
            paged_offset(px(-800.0), max, view, Direction::Next),
            px(-1000.0)
        );
    }

    #[test]
    fn previous_moves_a_page_and_stops_at_the_start() {
        let (max, view) = (px(1000.0), px(500.0));
        assert_eq!(
            paged_offset(px(-600.0), max, view, Direction::Previous),
            px(-200.0)
        );
        assert_eq!(
            paged_offset(px(-100.0), max, view, Direction::Previous),
            px(0.0)
        );
    }

    #[test]
    fn a_row_that_fits_does_not_move() {
        assert_eq!(
            paged_offset(px(0.0), px(0.0), px(500.0), Direction::Next),
            px(0.0)
        );
    }
}
