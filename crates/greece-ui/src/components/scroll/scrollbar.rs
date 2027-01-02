//! A scrollbar bound to a scroll handle.
//!
//! Responsibility: draw one scrollbar for one axis of a [`ScrollHandle`] and
//! turn pointer input on it into offset changes. Thumb maths lives in
//! `thumb.rs`. Layer: it floats over the scrolled content (no fill of its
//! own except the faint track while it is shown).
//!
//! Modes: [`ScrollbarMode::Auto`] fades in on scroll or hover and fades out
//! after a short delay. [`ScrollbarMode::Always`] stays visible.
//! [`ScrollbarMode::Passive`] stays visible and ignores the pointer, as a
//! position indicator only.
//!
//! Pointer: drag the thumb, press the track to page toward the press. The
//! wheel and trackpad work through the scroll area. Keyboard: the scrollbar
//! is not a tab stop. Its [`ScrollArea`](crate::ScrollArea) handles
//! arrows, Page Up/Down, Home and End.
//!
//! States: default, hover (thumb takes `scrollbar_thumb_hover`), pressed
//! (same as hover while dragging). There is no disabled state: a scrollbar
//! that cannot scroll draws no thumb. Motion: the fade uses a spring and
//! jumps to its end when motion is reduced.
//!
//! ```ignore
//! Scrollbar::new("list-bar", &handle).mode(ScrollbarMode::Always)
//! ```

use crate::blocks::{Scope, Slot};
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    App, Axis, Bounds, Context, Div, DragMoveEvent, ElementId, Empty, Entity, Hsla, MouseButton,
    MouseDownEvent, MouseUpEvent, Pixels, Point, Role, ScrollHandle, Stateful, Window, div, px,
};

use super::smooth_scroll::SmoothScroll;
use super::thumb::{Thumb, drag_target};
use crate::blocks::behavior::{PAGE_SHARE, set_axis};
use crate::motion::{FrameClock, MotionContextExt as _, MotionSettings, Settling, Springs};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// How long an auto scrollbar stays after the last scroll or hover.
/// A non-scaling timing, in the spirit of platform overlay scrollbars.
const LINGER: Duration = Duration::from_millis(1000);

/// When a scrollbar is visible.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollbarMode {
    /// Fade in on scroll or hover, fade out after a delay.
    #[default]
    Auto,
    /// Always visible and interactive.
    Always,
    /// Always visible, never takes pointer input. A position indicator.
    Passive,
}

impl ScrollbarMode {
    fn interactive(self) -> bool {
        self != Self::Passive
    }
}

/// Where a thumb drag began.
#[derive(Clone, Copy, Debug)]
struct DragStart {
    pointer: f32,
    scrolled: f32,
}

/// Fade, hover and drag state of one scrollbar. Owned by an entity so it
/// survives frames; the [`Scrollbar`] view holds no state.
pub(crate) struct ScrollbarState {
    opacity: Settling,
    hovered: bool,
    drag: Option<DragStart>,
    last_scrolled: f32,
    active_since: Option<Instant>,
    clock: FrameClock,
}

impl ScrollbarState {
    pub(crate) fn new() -> Self {
        Self {
            opacity: Springs::gentle(0.0),
            hovered: false,
            drag: None,
            last_scrolled: 0.0,
            active_since: None,
            clock: FrameClock::new(),
        }
    }

    /// The area or the bar is hovered.
    pub(crate) fn set_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        if self.hovered != hovered {
            self.hovered = hovered;
            if hovered {
                self.active_since = Some(cx.background_executor().now());
            }
            cx.notify();
        }
    }

    /// Advances the fade one frame. Returns the opacity to paint and whether
    /// another frame is needed. `now` is gpui's clock (virtual in tests).
    fn tick(
        &mut self,
        mode: ScrollbarMode,
        scrolled: f32,
        motion: MotionSettings,
        now: Instant,
    ) -> (f32, bool) {
        if (scrolled - self.last_scrolled).abs() > 0.01 {
            self.last_scrolled = scrolled;
            self.active_since = Some(now);
        }
        let lingering = self
            .active_since
            .is_some_and(|since| now.duration_since(since) < LINGER);
        let shown = match mode {
            ScrollbarMode::Always | ScrollbarMode::Passive => true,
            ScrollbarMode::Auto => self.hovered || self.drag.is_some() || lingering,
        };
        self.opacity.set_target(if shown { 1.0 } else { 0.0 });
        self.opacity.advance(self.clock.tick(now), &motion);
        let again = lingering || !self.opacity.resting();
        (self.opacity.value().clamp(0.0, 1.0), again)
    }
}

/// Marker payload of a thumb drag. Lets the track listen for drag moves
/// without reacting to unrelated drags.
#[derive(Clone, Copy)]
struct ScrollbarDrag;

fn component(point: Point<Pixels>, axis: Axis) -> f32 {
    match axis {
        Axis::Vertical => point.y.as_f32(),
        Axis::Horizontal => point.x.as_f32(),
    }
}

fn length(size: gpui::Size<Pixels>, axis: Axis) -> f32 {
    match axis {
        Axis::Vertical => size.height.as_f32(),
        Axis::Horizontal => size.width.as_f32(),
    }
}

/// Everything the pointer handlers need, read fresh at event time.
#[derive(Clone)]
struct Measure {
    handle: ScrollHandle,
    axis: Axis,
    corner: f32,
}

impl Measure {
    fn viewport(&self) -> f32 {
        length(self.handle.bounds().size, self.axis)
    }
    fn max(&self) -> f32 {
        component(self.handle.max_offset(), self.axis).max(0.0)
    }
    fn scrolled(&self) -> f32 {
        -component(self.handle.offset(), self.axis)
    }
    fn track(&self) -> f32 {
        (self.viewport() - self.corner).max(0.0)
    }
    fn thumb(&self) -> Option<Thumb> {
        Thumb::new(self.viewport(), self.max(), self.scrolled(), self.track())
    }
    fn origin(&self) -> f32 {
        let b: Bounds<Pixels> = self.handle.bounds();
        component(b.origin, self.axis)
    }
}

/// A scrollbar for one axis of a [`ScrollHandle`].
#[derive(IntoElement)]
pub struct Scrollbar {
    id: ElementId,
    handle: ScrollHandle,
    axis: Axis,
    mode: ScrollbarMode,
    corner: bool,
    label: Option<Msg>,
    state: Option<Entity<ScrollbarState>>,
    smooth: Option<SmoothScroll>,
}

impl Scrollbar {
    /// Creates a vertical scrollbar over `handle`.
    pub fn new(id: impl Into<ElementId>, handle: &ScrollHandle) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            axis: Axis::Vertical,
            mode: ScrollbarMode::default(),
            corner: false,
            label: None,
            state: None,
            smooth: None,
        }
    }

    /// Chooses the axis. Vertical by default.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Chooses when the bar is visible.
    pub fn mode(mut self, mode: ScrollbarMode) -> Self {
        self.mode = mode;
        self
    }

    /// Leaves room for the other axis's bar at the end of the track.
    pub fn reserve_corner(mut self, reserve: bool) -> Self {
        self.corner = reserve;
        self
    }

    /// Overrides the accessible name with another message.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Pages by gliding through `smooth` instead of jumping.
    pub fn smooth(mut self, smooth: &SmoothScroll) -> Self {
        self.smooth = Some(smooth.clone());
        self
    }

    /// Shares fade state with a parent that also drives hover.
    pub(crate) fn state(mut self, state: &Entity<ScrollbarState>) -> Self {
        self.state = Some(state.clone());
        self
    }
}

/// The bar's frame: an absolute strip along one edge, named and valued for
/// assistive technology. It is drawn empty when the thumb is hidden.
fn frame(id: &ElementId, measure: &Measure, label: Option<Msg>, hit: f32) -> Stateful<Div> {
    let axis = measure.axis;
    let default_label = match axis {
        Axis::Vertical => "greece-scrollbar-vertical",
        Axis::Horizontal => "greece-scrollbar-horizontal",
    };
    let name = label.unwrap_or_else(|| Msg::key(default_label)).resolve();
    let root = div()
        .id(id.clone())
        .accessibility_id(id.to_string())
        .role(Role::ScrollBar)
        .aria_label(name)
        .aria_orientation(match axis {
            Axis::Vertical => gpui::Orientation::Vertical,
            Axis::Horizontal => gpui::Orientation::Horizontal,
        })
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(f64::from(measure.max()))
        .aria_numeric_value(f64::from(measure.scrolled()))
        .absolute();
    match axis {
        Axis::Vertical => root.top_0().right_0().bottom(px(measure.corner)).w(px(hit)),
        Axis::Horizontal => root
            .left_0()
            .bottom_0()
            .right(px(measure.corner))
            .h(px(hit)),
    }
}

/// The thumb, placed on the track. Colors already carry the fade opacity.
fn thumb_bar(
    id: &ElementId,
    axis: Axis,
    thumb: &Thumb,
    color: Hsla,
    hover: Hsla,
    (thumb_px, margin): (f32, f32),
) -> Stateful<Div> {
    let bar = div()
        .id((id.clone(), "thumb"))
        .debug_selector({
            let name = format!("{id}-thumb");
            move || name.clone()
        })
        .absolute()
        .rounded(px(thumb_px / 2.0))
        .bg(color)
        .hover(move |s| s.bg(hover));
    match axis {
        Axis::Vertical => bar
            .top(px(thumb.start))
            .h(px(thumb.len))
            .right(px(margin))
            .w(px(thumb_px)),
        Axis::Horizontal => bar
            .left(px(thumb.start))
            .w(px(thumb.len))
            .bottom(px(margin))
            .h(px(thumb_px)),
    }
}

/// Press on the track: page toward the press, unless it hit the thumb.
fn track_press(
    measure: Measure,
    smooth: Option<SmoothScroll>,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        let Some(thumb) = measure.thumb() else { return };
        let pos = component(event.position, measure.axis) - measure.origin();
        let side = thumb.side(pos);
        if side == 0 {
            return;
        }
        if let Some(smooth) = &smooth {
            smooth.page(side);
        } else {
            let step = measure.viewport() * PAGE_SHARE * f32::from(side);
            let target = (measure.scrolled() + step).clamp(0.0, measure.max());
            set_axis(&measure.handle, measure.axis, px(target));
        }
        window.refresh();
        cx.stop_propagation();
    }
}

/// Drag of the thumb: turns pointer travel into an offset.
fn drag_move(
    measure: Measure,
    state: Entity<ScrollbarState>,
) -> impl Fn(&DragMoveEvent<ScrollbarDrag>, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        let Some(start) = state.read(cx).drag else {
            return;
        };
        let Some(thumb) = measure.thumb() else { return };
        let delta = component(event.event.position, measure.axis) - start.pointer;
        let target = drag_target(
            &thumb,
            start.scrolled,
            delta,
            measure.max(),
            measure.track(),
        );
        set_axis(&measure.handle, measure.axis, px(target));
        window.refresh();
    }
}

/// Lets the thumb start a drag on press and end it on release.
fn grab(bar: Stateful<Div>, state: &Entity<ScrollbarState>, measure: &Measure) -> Stateful<Div> {
    let axis = measure.axis;
    let (down_state, up_state, up_out_state) = (state.clone(), state.clone(), state.clone());
    let measure = measure.clone();
    let release = |state: Entity<ScrollbarState>| {
        move |_: &MouseUpEvent, _: &mut Window, cx: &mut App| {
            state.update(cx, |s, cx| {
                s.drag = None;
                cx.notify();
            });
        }
    };
    bar.cursor_default()
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            down_state.update(cx, |s, cx| {
                s.drag = Some(DragStart {
                    pointer: component(event.position, axis),
                    scrolled: measure.scrolled(),
                });
                cx.notify();
            });
            cx.stop_propagation();
        })
        .on_mouse_up(MouseButton::Left, release(up_state))
        .on_mouse_up_out(MouseButton::Left, release(up_out_state))
        .on_drag(ScrollbarDrag, |_, _, _, cx| cx.new(|_| Empty))
}

impl RenderOnce for Scrollbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            handle,
            axis,
            mode,
            corner,
            label,
            state,
            smooth,
        } = self;
        let state = state.unwrap_or_else(|| {
            Scope::new(&id).slot(Slot::Part("state"), window, cx, |_, _| ScrollbarState::new())
        });
        let theme = cx.theme().clone();
        let metrics = &theme.metrics;
        let hit = metrics.scrollbar_hit_width;
        let measure = Measure {
            handle,
            axis,
            corner: if corner { hit } else { 0.0 },
        };
        let motion = cx.motion_settings();
        let scrolled = measure.scrolled();
        // gpui's clock: the virtual one in tests, so `advance_clock` moves the fade.
        let now = cx.background_executor().now();
        let (opacity, again) = state.update(cx, |s, _| s.tick(mode, scrolled, motion, now));
        if again {
            window.request_animation_frame();
        }
        let dragging = state.read(cx).drag.is_some();
        let root = frame(&id, &measure, label, hit);
        let Some(thumb) = measure.thumb().filter(|_| opacity > 0.01) else {
            return root;
        };

        let thumb_px = metrics.scrollbar_width;
        let margin = ((hit - thumb_px) / 2.0).max(0.0);
        let color = if dragging {
            theme.scrollbar_thumb_hover
        } else {
            theme.scrollbar_thumb
        };
        let bar = thumb_bar(
            &id,
            axis,
            &thumb,
            color.opacity(opacity),
            theme.scrollbar_thumb_hover.opacity(opacity),
            (thumb_px, margin),
        );
        let root = root.bg(theme.scrollbar_track.opacity(opacity));
        if !mode.interactive() {
            return root.child(bar);
        }

        let hover_state = state.clone();
        root.occlude()
            .on_hover(move |hovered, _, cx| {
                hover_state.update(cx, |s, cx| s.set_hovered(*hovered, cx));
            })
            .on_mouse_down(MouseButton::Left, track_press(measure.clone(), smooth))
            .on_drag_move::<ScrollbarDrag>(drag_move(measure.clone(), state.clone()))
            .child(grab(bar, &state, &measure))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_bar_fades_in_on_scroll_and_out_after_the_linger() {
        let mut state = ScrollbarState::new();
        let calm = MotionSettings::default();
        let (opacity, _) = state.tick(ScrollbarMode::Auto, 0.0, calm, Instant::now());
        assert_eq!(opacity, 0.0);
        let (_, again) = state.tick(ScrollbarMode::Auto, 40.0, calm, Instant::now());
        assert!(again, "a scroll keeps frames coming");
        state.active_since = Some(Instant::now() - LINGER * 2);
        state.opacity = Springs::gentle(1.0);
        let (_, again) = state.tick(ScrollbarMode::Auto, 40.0, calm, Instant::now());
        assert!(again, "fading out needs frames");
    }

    #[test]
    fn always_mode_is_shown_at_once_when_motion_is_reduced() {
        let mut state = ScrollbarState::new();
        let reduced = MotionSettings::new(Default::default(), true);
        let (opacity, again) = state.tick(ScrollbarMode::Always, 0.0, reduced, Instant::now());
        assert_eq!(opacity, 1.0);
        assert!(!again);
    }

    #[test]
    fn only_passive_ignores_the_pointer() {
        assert!(ScrollbarMode::Auto.interactive());
        assert!(ScrollbarMode::Always.interactive());
        assert!(!ScrollbarMode::Passive.interactive());
    }
}
