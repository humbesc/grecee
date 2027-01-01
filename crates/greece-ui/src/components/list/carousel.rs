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
//! Motion: a page glides through `SmoothScroll` when content motion is on
//! (`glides`). With reduced motion or a theme that turns content motion off,
//! a page jumps at once.
//!
//! shortcut: `SmoothScroll` has its own spring, not the theme's `Content` one.
//! Upgrade when `Springs` gets a position preset.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Axis, ElementId, Pixels, Role, ScrollHandle, SharedString, StyleRefinement,
    Window, div, px,
};

use crate::blocks::behavior::{page_offset, set_axis};
use crate::blocks::visual::{EdgeFade, FadeEdge};
use crate::blocks::motion::glides;
use crate::blocks::{Scope, Slot};
use crate::components::scroll::{ScrollKey, SmoothScroll};
use crate::motion::MotionSettings;
use crate::blocks::{Border, ControlData, Layer, Radius, Shape, Transitions};
use crate::components::style::StateStyle;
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

/// Moves the handle one page: a glide when `smooth` is given, else a jump.
fn page(handle: &ScrollHandle, smooth: Option<&SmoothScroll>, direction: Direction) {
    if let Some(smooth) = smooth {
        let width = handle.bounds().size.width * PAGE_FRACTION;
        let sign = if direction == Direction::Next { 1.0 } else { -1.0 };
        smooth.scroll_by(width * sign, px(0.0));
        return;
    }
    let x = page_offset(
        handle.offset().x,
        handle.max_offset().x,
        handle.bounds().size.width,
        direction == Direction::Next,
        PAGE_FRACTION,
    );
    set_axis(handle, Axis::Horizontal, -x);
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
            None => Scope::new(&self.id)
                .slot(Slot::Part("handle"), window, cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone(),
        };
        let glide = Scope::new(&self.id)
            .slot(Slot::Scroll, window, cx, |_, _| SmoothScroll::new(&handle))
            .read(cx)
            .clone();
        glide.tick(window, cx);
        // Pages started while motion is off must not leave a glide running.
        let smooth = glides(&cx.theme().motion, &MotionSettings::from_app(cx)).then_some(glide);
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
        let key_smooth = smooth.clone();
        let previous_smooth = smooth.clone();
        let next_smooth = smooth;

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
                page(&key_handle, key_smooth.as_ref(), direction);
                cx.stop_propagation();
            })
            .child(NavButton::new(
                format!("{}-previous", self.id),
                PREVIOUS_GLYPH,
                "greece-carousel-previous",
                !has_previous,
                move |_window, _cx| page(&previous_handle, previous_smooth.as_ref(), Direction::Previous),
            ))
            .child(viewport)
            .child(NavButton::new(
                format!("{}-next", self.id),
                NEXT_GLYPH,
                "greece-carousel-next",
                !has_next,
                move |_window, _cx| page(&next_handle, next_smooth.as_ref(), Direction::Next),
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let color = if self.disabled {
            theme.text_disabled
        } else {
            theme.text_primary
        };
        let disabled = self.disabled;
        let on_press = self.on_press;
        // No fill of its own: the button sits on the strip's surface.
        let mut control = ControlData::new(self.id, Role::Button);
        control.name = Some(self.label);
        control.disabled = disabled;
        control.frame.layer = Layer::Clear;
        control.frame.shape = Shape::new(Radius::Full, Border::None);
        control.frame.transitions = Transitions::pressable();
        control.states = StateStyle::new()
            .hover(StyleRefinement::default().bg(theme.row_hover))
            .pressed(StyleRefinement::default().bg(theme.row_active));
        let base = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(metrics.control_height_sm))
            .text_size(px(metrics.font_size_lg))
            .text_color(color)
            .child(self.glyph);
        let button = control.wire(base, window, cx);
        if disabled {
            button
        } else {
            button
                .cursor_pointer()
                .on_click(move |_, window, cx| on_press(window, cx))
        }
    }
}
