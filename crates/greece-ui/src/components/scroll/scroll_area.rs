//! A clipped region that scrolls its children and shows a scrollbar.
//!
//! Responsibility: compose a scrolling viewport, its [`Scrollbar`]s and the
//! input rules (wheel notch, keyboard) around one [`ScrollHandle`]. Layer:
//! `page` or `surface`, whichever it is placed on. It paints nothing itself.
//!
//! Give the area a size with the usual style methods (`h(px(..))`, `size_full()`).
//!
//! ```ignore
//! ScrollArea::new("log")
//!     .h(px(240.0))
//!     .scrollbar(ScrollbarMode::Auto)
//!     .child(long_content)
//! ```
//!
//! Keyboard (when the area has focus): Up and Down scroll one line, Page
//! Up/Page Down and Space scroll a page, Home and End jump to the ends.
//! Left and Right scroll a horizontal area. States: default, focus-visible
//! (focus ring on the edge). There is no disabled state. Motion: keyboard and
//! page moves glide through [`SmoothScroll`] when one is given, and jump
//! otherwise, and always jump when motion is reduced.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Axis, Div, ElementId, FocusHandle, KeyDownEvent, Pixels, Point, Refineable,
    Role, ScrollEvent, ScrollHandle, StyleRefinement, Window, div, px,
};

use super::notch::WheelNotch;
use super::scrollbar::{Scrollbar, ScrollbarMode, ScrollbarState};
use super::smooth_scroll::SmoothScroll;
use super::thumb::ScrollKey;
use crate::blocks::behavior::keyed_handle;
use crate::blocks::{Scope, Slot};
use crate::blocks::visual::FocusRing;
use crate::blocks::levels::{ControlData, TabStop};
use crate::blocks::visual::Layer;
use crate::interactive::{Interaction, interactive};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// A region that scrolls its children.
#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    vertical: bool,
    horizontal: bool,
    handle: Option<ScrollHandle>,
    mode: ScrollbarMode,
    pad_for_bar: bool,
    notch: Option<WheelNotch>,
    smooth: Option<SmoothScroll>,
    keyboard: bool,
    label: Option<Msg>,
    focus_handle: Option<FocusHandle>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl ScrollArea {
    /// Creates a vertical scroll area with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            vertical: true,
            horizontal: false,
            handle: None,
            mode: ScrollbarMode::default(),
            pad_for_bar: false,
            notch: None,
            smooth: None,
            keyboard: true,
            label: None,
            focus_handle: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// Scrolls vertically only. This is the default.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self.horizontal = false;
        self
    }

    /// Scrolls horizontally only.
    pub fn horizontal(mut self) -> Self {
        self.vertical = false;
        self.horizontal = true;
        self
    }

    /// Scrolls in both directions.
    pub fn both(mut self) -> Self {
        self.vertical = true;
        self.horizontal = true;
        self
    }

    /// Uses a caller-owned handle, to read or set the offset from outside.
    pub fn handle(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    /// Chooses when the scrollbars show.
    pub fn scrollbar(mut self, mode: ScrollbarMode) -> Self {
        self.mode = mode;
        self
    }

    /// Reserves room at the end of the content so a bar never covers it.
    pub fn padding_for_bar(mut self, pad: bool) -> Self {
        self.pad_for_bar = pad;
        self
    }

    /// Makes one wheel notch a fixed number of lines.
    pub fn wheel_notch(mut self, notch: WheelNotch) -> Self {
        self.notch = Some(notch);
        self
    }

    /// Glides keyboard and page moves through `smooth`. It must be built on
    /// the same handle as this area.
    pub fn smooth(mut self, smooth: &SmoothScroll) -> Self {
        self.smooth = Some(smooth.clone());
        self
    }

    /// Turns the keyboard handling (and the tab stop) on or off. On by default.
    pub fn keyboard(mut self, keyboard: bool) -> Self {
        self.keyboard = keyboard;
        self
    }

    /// Overrides the accessible name.
    pub fn aria_label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Tracks a caller-owned focus handle.
    pub fn focus_handle(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }
}

impl gpui::Styled for ScrollArea {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Sets both offset components from distances scrolled from the start.
fn jump(handle: &ScrollHandle, scrolled: Point<f32>) {
    handle.set_offset(gpui::point(px(-scrolled.x), px(-scrolled.y)));
}

fn scrolled(handle: &ScrollHandle) -> Point<f32> {
    let o = handle.offset();
    gpui::point(-o.x.as_f32(), -o.y.as_f32())
}

/// Where the keyboard sends the region, or `None` when the key is not ours.
fn key_target(
    key: &str,
    handle: &ScrollHandle,
    vertical: bool,
    horizontal: bool,
    line: f32,
) -> Option<Point<f32>> {
    let now = scrolled(handle);
    let (max, view) = (handle.max_offset(), handle.bounds().size);
    let mut next = now;
    let mut handled = false;
    if vertical && let Some(k) = ScrollKey::vertical(key) {
        next.y = k.target(now.y, view.height.as_f32(), max.y.as_f32(), line);
        handled = true;
    }
    if horizontal && let Some(k) = ScrollKey::horizontal(key) {
        next.x = k.target(now.x, view.width.as_f32(), max.x.as_f32(), line);
        handled = true;
    }
    handled.then_some(next)
}

/// The key-down handler: arrows, paging, Home and End move the region.
fn key_handler(
    handle: ScrollHandle,
    smooth: Option<SmoothScroll>,
    vertical: bool,
    horizontal: bool,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        if event.keystroke.modifiers.number_of_modifiers() > 0 {
            return;
        }
        let line = window.line_height().as_f32();
        let Some(next) = key_target(
            event.keystroke.key.as_str(),
            &handle,
            vertical,
            horizontal,
            line,
        ) else {
            return;
        };
        match &smooth {
            Some(smooth) => smooth.scroll_to(px(next.x), px(next.y)),
            None => jump(&handle, next),
        }
        window.refresh();
        cx.stop_propagation();
    }
}

/// Whether this area takes a wheel event with delta `(dx, dy)`: it can scroll
/// on an axis the event moves along. A horizontal-only area also takes a
/// vertical delta, as the wheel handler maps it to sideways.
fn takes_wheel(
    dx: Pixels,
    dy: Pixels,
    max: Point<Pixels>,
    vertical: bool,
    horizontal: bool,
) -> bool {
    let zero = Pixels::ZERO;
    let sideways = if vertical {
        dx
    } else if dx != zero {
        dx
    } else {
        dy
    };
    (vertical && dy != zero && max.y > zero) || (horizontal && sideways != zero && max.x > zero)
}

/// Stops a wheel event at this area when this area takes it, so a parent
/// scroll area never moves while the pointer is over this one. This holds at
/// the edge too: reaching the end of a child does not hand the wheel to the
/// parent (no scroll chaining). An event along an axis this area cannot
/// scroll (a sideways swipe over a vertical-only area) passes on, so a
/// `Swipe` around the area still sees it.
fn consume_wheel(
    handle: ScrollHandle,
    last: Rc<Cell<Point<Pixels>>>,
    vertical: bool,
    horizontal: bool,
) -> impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        let now = handle.offset();
        let moved = now != last.get();
        last.set(now);
        let delta = event
            .delta
            .pixel_delta(window.line_height(), window.viewport_size());
        if moved || takes_wheel(delta.x, delta.y, handle.max_offset(), vertical, horizontal) {
            cx.stop_propagation();
        }
    }
}

/// The wheel handler: moves the region by whole notches.
fn wheel_handler(
    notch: WheelNotch,
    handle: ScrollHandle,
    vertical: bool,
    horizontal: bool,
) -> impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        let Some(delta) = notch.distance(&event.delta, window.line_height()) else {
            return;
        };
        let (mut dx, mut dy) = (delta.x, delta.y);
        if !vertical {
            dy = gpui::Pixels::ZERO;
            if dx == gpui::Pixels::ZERO {
                dx = delta.y;
            }
        }
        if !horizontal {
            dx = gpui::Pixels::ZERO;
        }
        let old = handle.offset();
        let max = handle.max_offset();
        let next = gpui::point(
            (old.x + dx).clamp(-max.x, gpui::Pixels::ZERO),
            (old.y + dy).clamp(-max.y, gpui::Pixels::ZERO),
        );
        if next != old {
            handle.set_offset(next);
            window.refresh();
            cx.stop_propagation();
        }
    }
}

/// The content box inside the viewport, padded so the bars do not cover it.
fn content_box(vertical: bool, horizontal: bool, pad_for_bar: bool, hit: f32) -> Div {
    let mut content = div().min_w_full().min_h_full();
    if horizontal {
        content = content.flex_none();
    }
    if pad_for_bar {
        if vertical {
            content = content.pr(px(hit));
        }
        if horizontal {
            content = content.pb(px(hit));
        }
    }
    content
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            vertical,
            horizontal,
            handle,
            mode,
            pad_for_bar,
            notch,
            smooth,
            keyboard,
            label,
            focus_handle,
            style,
            children,
        } = self;
        let handle = handle.unwrap_or_else(|| {
            keyed_handle(&id, window, cx)
        });
        let scope = Scope::new(&id);
        let v_state =
            scope.slot(Slot::Part("v-state"), window, cx, |_, _| ScrollbarState::new());
        let h_state =
            scope.slot(Slot::Part("h-state"), window, cx, |_, _| ScrollbarState::new());
        if let Some(smooth) = &smooth {
            smooth.tick(window, cx);
        }
        let theme = cx.theme().clone();
        let hit = theme.metrics.scrollbar_hit_width;

        let name = label.unwrap_or_else(|| Msg::key("greece-scroll-area-label"));
        let mut viewport = viewport_frame(&id, name, focus_handle, keyboard, &theme, &handle);
        if vertical {
            viewport = viewport.overflow_y_scroll();
        }
        if horizontal {
            viewport = horizontal_scroll(viewport);
        }
        // The offset GPUI last drew, kept across frames. Synced every frame so
        // keys, scrollbar drags and code moves do not look like wheel moves.
        let last_offset = scope
            .slot(Slot::Part("wheel-last"), window, cx, |_, _| {
                Rc::new(Cell::new(handle.offset()))
            })
            .read(cx)
            .clone();
        last_offset.set(handle.offset());
        viewport = viewport.on_scroll(consume_wheel(
            handle.clone(),
            last_offset,
            vertical,
            horizontal,
        ));
        if keyboard {
            viewport = viewport.on_key_down(key_handler(
                handle.clone(),
                smooth.clone(),
                vertical,
                horizontal,
            ));
        }

        let mut content = content_box(vertical, horizontal, pad_for_bar, hit);
        if let Some(notch) = notch {
            content = content.on_scroll(wheel_handler(notch, handle.clone(), vertical, horizontal));
        }

        let hover_v = v_state.clone();
        let hover_h = h_state.clone();
        let mut base = div().relative().overflow_hidden();
        base.style().refine(&style);
        // No fill of its own (Layer::Clear). `wire` installs the one hover listener.
        let mut control = ControlData::new((id.clone(), "root"), Role::GenericContainer);
        control.frame.layer = Layer::Clear;
        control.ring = false;
        control.tab_stop = TabStop::Skip;
        control.hover.push(Rc::new(move |hovered, _, cx| {
            hover_v.update(cx, |s, cx| s.set_hovered(hovered, cx));
            hover_h.update(cx, |s, cx| s.set_hovered(hovered, cx));
        }));
        let root = control.wire(base, window, cx);
        let root = root.child(viewport.child(content.children(children)));
        let both = vertical && horizontal;
        let bars = [
            (vertical, Axis::Vertical, &v_state),
            (horizontal, Axis::Horizontal, &h_state),
        ];
        bars.into_iter()
            .filter(|(shown, _, _)| *shown)
            .fold(root, |root, (_, axis, state)| {
                root.child(bar(&id, &handle, axis, mode, both, state, &smooth))
            })
    }
}

/// The scrolling viewport: named, focusable when it takes keys, and ringed
/// when focused from the keyboard.
fn viewport_frame(
    id: &ElementId,
    name: Msg,
    focus: Option<FocusHandle>,
    keyboard: bool,
    theme: &crate::theme::Theme,
    handle: &ScrollHandle,
) -> impl gpui::StatefulInteractiveElement + ParentElement + Styled + IntoElement {
    let viewport = interactive(
        div(),
        Interaction {
            id: id.clone(),
            role: Role::ScrollView,
            label: name.resolve(),
            disabled: false,
            focus,
            focusable: keyboard,
        },
    )
    .size_full();
    FocusRing::apply(viewport, theme).track_scroll(handle)
}

/// Horizontal overflow. The viewport is a flex row so the content box
/// (`flex_none`) takes its full content width: in a block parent it would be
/// stretched to the viewport and the handle would see nothing to scroll.
fn horizontal_scroll<E: gpui::StatefulInteractiveElement + Styled>(element: E) -> E {
    element.flex().overflow_x_scroll()
}

fn bar(
    id: &ElementId,
    handle: &ScrollHandle,
    axis: Axis,
    mode: ScrollbarMode,
    corner: bool,
    state: &gpui::Entity<ScrollbarState>,
    smooth: &Option<SmoothScroll>,
) -> Scrollbar {
    let suffix = match axis {
        Axis::Vertical => "v-bar",
        Axis::Horizontal => "h-bar",
    };
    let mut bar = Scrollbar::new((id.clone(), suffix), handle)
        .axis(axis)
        .mode(mode)
        .reserve_corner(corner)
        .state(state);
    if let Some(smooth) = smooth {
        bar = bar.smooth(smooth);
    }
    bar
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_ignored_on_the_wrong_axis() {
        let handle = ScrollHandle::new();
        assert!(key_target("left", &handle, true, false, 20.0).is_none());
        assert!(key_target("down", &handle, false, true, 20.0).is_none());
    }

    #[test]
    fn a_vertical_area_lets_a_sideways_swipe_pass() {
        let max = gpui::point(px(0.0), px(300.0));
        assert!(!takes_wheel(px(40.0), px(0.0), max, true, false));
        assert!(takes_wheel(px(40.0), px(10.0), max, true, false));
        assert!(takes_wheel(px(0.0), px(-5.0), max, true, false));
        // Nothing to scroll: nothing is taken.
        assert!(!takes_wheel(
            px(0.0),
            px(-5.0),
            gpui::point(px(0.0), px(0.0)),
            true,
            false
        ));
        // A horizontal-only area maps a vertical wheel to sideways.
        let wide = gpui::point(px(300.0), px(0.0));
        assert!(takes_wheel(px(0.0), px(-5.0), wide, false, true));
    }

    #[test]
    fn a_handled_key_returns_a_target() {
        let handle = ScrollHandle::new();
        assert!(key_target("end", &handle, true, false, 20.0).is_some());
        assert!(key_target("x", &handle, true, true, 20.0).is_none());
    }
}
