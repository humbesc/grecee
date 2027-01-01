//! A block built only while it is on screen.
//!
//! Responsibility: build the content of a block only while the block is near
//! the visible area, and keep the block's last height while it is not, so the
//! scroll range does not jump.
//!
//! The decision uses the previous frame's position, so content appears one
//! frame after the block comes within `margin` of the visible area. Until
//! the content has been built once, the block is `placeholder_height` tall.
//!
//! ```ignore
//! Lazy::new("chart", |_window, _cx| expensive_chart()).placeholder_height(px(240.0))
//! ```
//!
//! `Lazy` has no role of its own: its content carries the accessibility
//! nodes, and content that is not built is not in the tree.

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, ParentElement as _, Pixels, Styled as _, Window, div, px,
};

use crate::theme::ThemeContextExt as _;

/// What `Lazy` remembers between frames.
#[derive(Clone, Copy, Default)]
struct LazyState {
    /// Whether the content was built in the last frame.
    built: bool,
    /// Height of the block in the last frame in which it had content.
    height: Option<Pixels>,
}

type BuildFn = Box<dyn FnOnce(&mut Window, &mut App) -> AnyElement>;

/// Decides whether a block at `bounds` is near enough to `visible` to be built.
fn near(bounds: &Bounds<Pixels>, visible: &Bounds<Pixels>, margin: Pixels) -> bool {
    bounds.intersects(&visible.dilate(margin))
}

/// A block whose content is built only while it is on screen.
pub struct Lazy {
    id: ElementId,
    build: Option<BuildFn>,
    placeholder_height: Option<Pixels>,
    margin: Option<Pixels>,
}

impl Lazy {
    /// A lazy block. `build` runs only while the block is near the screen.
    pub fn new<E: IntoElement>(
        id: impl Into<ElementId>,
        build: impl FnOnce(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            build: Some(Box::new(move |window, cx| {
                build(window, cx).into_any_element()
            })),
            placeholder_height: None,
            margin: None,
        }
    }

    /// Height of the block before its content was built for the first time.
    /// Default: two large rows.
    pub fn placeholder_height(mut self, height: Pixels) -> Self {
        self.placeholder_height = Some(height);
        self
    }

    /// How far outside the visible area the block still counts as on screen.
    /// Default: two large rows.
    pub fn margin(mut self, margin: Pixels) -> Self {
        self.margin = Some(margin);
        self
    }
}

/// Carried from layout to prepaint.
pub struct LazyLayout {
    content: Option<AnyElement>,
    margin: Pixels,
}

impl Element for Lazy {
    type RequestLayoutState = LazyLayout;
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let large_row = px(cx.theme().metrics.row_height_lg) * 2.0;
        let margin = self.margin.unwrap_or(large_row);
        let state = id.map_or_else(LazyState::default, |id| {
            window.with_element_state(id, |state: Option<LazyState>, _| {
                let state = state.unwrap_or_default();
                (state, state)
            })
        });

        let mut base = div().w_full();
        let mut content = None;
        if state.built
            && let Some(build) = self.build.take()
        {
            content = Some(div().w_full().child(build(window, cx)).into_any_element());
        } else {
            let height = state
                .height
                .or(self.placeholder_height)
                .unwrap_or(large_row);
            base = base.h(height);
        }
        let layout_id = match content.as_mut() {
            Some(content) => {
                let child = content.request_layout(window, cx);
                window.request_layout(base_style(base), [child], cx)
            }
            None => window.request_layout(base_style(base), [], cx),
        };
        (layout_id, LazyLayout { content, margin })
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let visible = window.content_mask().bounds;
        let wanted = near(&bounds, &visible, layout.margin);
        let had_content = layout.content.is_some();
        if let Some(id) = id {
            window.with_element_state(id, |state: Option<LazyState>, _| {
                let mut state = state.unwrap_or_default();
                if had_content {
                    state.height = Some(bounds.size.height);
                }
                state.built = wanted;
                ((), state)
            });
        }
        if wanted != had_content {
            // The decision takes effect in the next frame.
            window.request_animation_frame();
        }
        let mut content = layout.content.take()?;
        content.prepaint(window, cx);
        Some(content)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut Self::RequestLayoutState,
        content: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(content) = content {
            content.paint(window, cx);
        }
    }
}

/// The layout style of the block: the style `base` was given.
fn base_style(mut base: gpui::Div) -> gpui::Style {
    let mut style = gpui::Style::default();
    gpui::Refineable::refine(&mut style, base.style());
    style
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    fn rect(y: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(0.0), px(y)), size(px(100.0), px(h)))
    }

    #[test]
    fn a_block_inside_the_margin_counts_as_near() {
        let visible = rect(0.0, 100.0);
        assert!(near(&rect(50.0, 40.0), &visible, px(0.0)));
        assert!(!near(&rect(150.0, 40.0), &visible, px(0.0)));
        assert!(near(&rect(150.0, 40.0), &visible, px(60.0)));
    }
}
