//! Island: a control drawn as its own cached gpui view, so a fade frame
//! re-renders only that control and not the view that owns it (p7a).
//!
//! gpui draws a cached view that is an island alone when it is notified, and
//! reuses the cached views around it. A cached view is laid out from a fixed
//! size, not from its content. So the island works in two passes:
//! 1. Placed: drawn inline (uncached), it records the size its parent gave it.
//! 2. Cached: laid out at that size, it also lays its content out unbounded and
//!    records that natural size.
//!
//! While the two agree the island stays cached. When they differ the content
//! changed (a new label), so it is placed again once. When they still differ
//! right after a placed pass, the parent stretches or squeezes the control, and
//! the island stays inline for good: same look as a plain element, no saving.
//!
//! The island only helps inside a cached view. The window root renders on
//! every frame, so a control placed directly in it saves nothing.
//!
//! shortcut: while cached, a later change of the parent's size (a window that
//! narrows a flex row) is not followed until the owner renders a new content
//! size. Upgrade when gpui cached views can be measured by their parent.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Context, Element, ElementId, EntityId, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, Size, StyleRefinement, Window, div, px,
};

use crate::blocks::state::{Scope, Slot};
use crate::surface::Themed;
use crate::theme::{Theme, ThemeContextExt as _};

/// Builds the control's element. Called on every render of the island. Return
/// a lazy element (a `RenderOnce`), so the control renders in the theme the
/// owner had (see [`island`]).
pub type Build = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Room the content is laid out in to find its natural size.
const UNBOUNDED: f32 = 100_000.0;

/// Sizes closer than this are the same (layout rounding).
const SAME: f32 = 0.5;

fn same(a: Size<Pixels>, b: Size<Pixels>) -> bool {
    (f32::from(a.width) - f32::from(b.width)).abs() < SAME
        && (f32::from(a.height) - f32::from(b.height)).abs() < SAME
}

/// What the island knows about its size, shared with its measuring element.
#[derive(Default)]
struct Sizes {
    /// The size the parent gave it on the last placed pass.
    placed: Cell<Option<Size<Pixels>>>,
    /// The last placed pass has not been checked by a cached pass yet.
    fresh: Cell<bool>,
    /// Place it again on the next owner render.
    replace: Cell<bool>,
    /// The parent does not give it its natural size: stay inline.
    inline: Cell<bool>,
}

impl Sizes {
    /// Whether the owner lays the island out cached, and at what size.
    fn cached_size(&self) -> Option<Size<Pixels>> {
        if self.inline.get() || self.replace.get() {
            return None;
        }
        self.placed.get()
    }

    /// Records a measured size. Returns whether the owner must render again.
    fn record(&self, pass: Pass, size: Size<Pixels>) -> bool {
        match pass {
            Pass::Placed => {
                self.replace.set(false);
                let changed = self.placed.get().is_none_or(|was| !same(was, size));
                self.placed.set(Some(size));
                self.fresh.set(true);
                // The next owner render takes the cached path.
                changed && !self.inline.get()
            }
            Pass::Cached => {
                let fresh = self.fresh.replace(false);
                if self.placed.get().is_some_and(|placed| same(placed, size)) {
                    return false;
                }
                if fresh {
                    self.inline.set(true);
                } else {
                    self.replace.set(true);
                }
                true
            }
        }
    }
}

/// Which pass a measurement comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    Placed,
    Cached,
}

/// The view behind one control.
struct Island {
    build: Option<Build>,
    /// The theme active where the owner placed the control (a `Themed`
    /// subtree has its own). Drawn alone, the island wears it again.
    theme: Option<Theme>,
    sizes: Rc<Sizes>,
    pass: Pass,
    owner: EntityId,
}

impl Render for Island {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Wear the owner's theme only when it is not the active one: swapping
        // the theme global costs more than drawing the control.
        let child = match (&self.build, &self.theme) {
            (Some(build), Some(theme)) if cx.theme() != theme => {
                Themed::new(theme.clone(), build(window, cx)).into_any_element()
            }
            (Some(build), _) => build(window, cx),
            _ => div().into_any_element(),
        };
        let measure = Measure { child, sizes: self.sizes.clone(), pass: self.pass, owner: self.owner };
        match self.pass {
            Pass::Placed => measure.into_any_element(),
            // The content sits at the top left of an unbounded box, so it takes
            // its natural size. The empty box paints nothing and takes no input.
            Pass::Cached => div()
                .relative()
                .size(px(UNBOUNDED))
                .child(div().absolute().top_0().left_0().child(measure))
                .into_any_element(),
        }
    }
}

/// Lays `child` out unchanged and records its size. A size that needs the
/// owner to render again notifies it after the frame, never inside it.
struct Measure {
    child: AnyElement,
    sizes: Rc<Sizes>,
    pass: Pass,
    owner: EntityId,
}

impl Element for Measure {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.sizes.record(self.pass, bounds.size) {
            let owner = self.owner;
            cx.defer(move |cx| cx.notify(owner));
        }
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// The element of a control that animates without re-rendering its owner.
/// `build` makes the control each time the island renders: on every owner
/// render and on every frame of its own fades. Call in render, once per id.
pub fn island(id: &ElementId, build: Build, window: &mut Window, cx: &mut App) -> AnyElement {
    let owner = window.current_view();
    // Keyed state is observed by the view that creates it, so notifying it
    // would re-render the owner too. The keyed slot holds the island's handle
    // instead: the island itself has no observer.
    let entity = Scope::new(id)
        .slot(Slot::Part("island"), window, cx, |_, cx| {
            cx.new(|_| Island { build: None, theme: None, sizes: Rc::default(), pass: Pass::Placed, owner })
        })
        .read(cx)
        .clone();
    let theme = cx.theme().clone();
    let size = entity.update(cx, |island, _| {
        island.build = Some(build);
        island.theme = Some(theme);
        island.owner = owner;
        let size = island.sizes.cached_size();
        island.pass = if size.is_some() { Pass::Cached } else { Pass::Placed };
        size
    });
    match size {
        // `stale`: the owner rendered, so what the control shows may differ.
        Some(size) => entity
            .cached(StyleRefinement::default().w(size.width).h(size.height).flex_none())
            .stale(true)
            .island()
            .into_any_element(),
        None => entity.into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sz(w: f32, h: f32) -> Size<Pixels> {
        Size { width: px(w), height: px(h) }
    }

    #[test]
    fn first_placed_pass_asks_for_the_cached_path() {
        let sizes = Sizes::default();
        assert_eq!(sizes.cached_size(), None);
        assert!(sizes.record(Pass::Placed, sz(40.0, 24.0)));
        assert_eq!(sizes.cached_size(), Some(sz(40.0, 24.0)));
        assert!(!sizes.record(Pass::Cached, sz(40.2, 24.0)), "rounding is the same size");
        assert_eq!(sizes.cached_size(), Some(sz(40.0, 24.0)));
    }

    #[test]
    fn a_stretched_control_stays_inline() {
        let sizes = Sizes::default();
        sizes.record(Pass::Placed, sz(300.0, 24.0));
        assert!(sizes.record(Pass::Cached, sz(40.0, 24.0)));
        assert_eq!(sizes.cached_size(), None);
        assert!(!sizes.record(Pass::Placed, sz(300.0, 24.0)), "inline: no more owner renders");
        assert_eq!(sizes.cached_size(), None);
    }

    #[test]
    fn a_content_change_places_it_again_once() {
        let sizes = Sizes::default();
        sizes.record(Pass::Placed, sz(40.0, 24.0));
        sizes.record(Pass::Cached, sz(40.0, 24.0));
        // A longer label, seen on a later cached pass.
        assert!(sizes.record(Pass::Cached, sz(60.0, 24.0)));
        assert_eq!(sizes.cached_size(), None, "placed again");
        assert!(sizes.record(Pass::Placed, sz(60.0, 24.0)));
        assert_eq!(sizes.cached_size(), Some(sz(60.0, 24.0)));
    }
}
