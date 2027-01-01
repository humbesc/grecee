//! Drawing for [`Sides`].

use crate::shell::kit::frame::Frame;
use crate::shell::{Region, RegionResizer};
use gpui::{
    AnyElement, AnyView, App, IntoElement, ParentElement, Pixels, SharedString, Styled, div, px,
};
use greece_ui::ScrollArea;

use super::Sides;

impl Sides {
    /// Wraps a region view in a scroll area. The shell root stays clipped, so
    /// each region scrolls on its own. Keyboard handling is off: the region's
    /// own content owns focus and keys.
    fn scrolling(&self, id: String, view: AnyView) -> AnyElement {
        if !self.scroll {
            return view.into_any_element();
        }
        ScrollArea::new(SharedString::from(id))
            .keyboard(false)
            .size_full()
            .child(view)
            .into_any_element()
    }

    fn handle(
        &self,
        region: Region,
        start_size: Pixels,
        frame: &Frame,
        cx: &App,
    ) -> Option<AnyElement> {
        frame
            .resize
            .drag_handle(region, start_size, frame.updater, cx)
    }

    /// Draws `region` inline, or `None` when it is hidden, an overlay or empty.
    pub fn render_inline(&self, region: Region, frame: &Frame, cx: &App) -> Option<AnyElement> {
        if region == Region::Left && frame.nav.active {
            return None;
        }
        let panel = self.regions.get(&region)?;
        let behavior = self.behavior_of(region, frame);
        if behavior.is_hidden() || behavior.is_overlay() {
            return None;
        }

        let size = self.inline_size(region, frame);
        let show_handle = self.handle_visible(region, frame);
        if size <= px(0.0) && !show_handle {
            return None;
        }

        let handle_size = if show_handle {
            RegionResizer::HANDLE_SIZE
        } else {
            px(0.0)
        };
        let content_size = (size - handle_size).max(px(0.0));
        let id = format!("greece-scroll-{}", region.name());
        let content = div()
            .flex_none()
            .overflow_hidden()
            .child(self.scrolling(id, panel.view().clone()));

        if !region.is_horizontal() {
            return None;
        }
        let mut wrapper = div()
            .relative()
            .flex()
            .flex_row()
            .flex_none()
            .w(size)
            .h_full()
            .child(content.w(content_size).h_full());
        if region.is_trailing() {
            wrapper = wrapper.justify_end();
        }
        if show_handle {
            if let Some(handle) = self.handle(region, size, frame, cx) {
                wrapper = wrapper.child(handle);
            }
        }
        Some(wrapper.into_any_element())
    }

    /// Draws `region` as an overlay at its resolved size.
    ///
    /// Overlay regions share the resize handles of inline regions. The shared
    /// handle places itself on the inner edge, inside the overlay wrapper and
    /// above the panel content so the overlay can be dragged back to inline.
    pub fn render_overlay(&self, region: Region, frame: &Frame, cx: &App) -> Option<AnyElement> {
        let panel = self.regions.get(&region)?;
        let behavior = self.behavior_of(region, frame);
        if behavior.is_hidden() || !behavior.is_overlay() || !panel.is_open() {
            return None;
        }

        let size = self.overlay_size(region, frame);
        let show_handle = self.handle_visible(region, frame);
        if size <= px(0.0) && !show_handle {
            return None;
        }

        let mut element = div().absolute();
        element = if !region.is_horizontal() {
            element.inset_0()
        } else if region.is_trailing() {
            element.right_0().top_0().bottom_0().w(size)
        } else {
            element.left_0().top_0().bottom_0().w(size)
        };
        // Clip panel content to the overlay, but keep the wrapper's overflow
        // visible so a zero-sized overlay still exposes its resize handle.
        let id = format!("greece-scroll-overlay-{}", region.name());
        let content = div()
            .size_full()
            .overflow_hidden()
            .child(self.scrolling(id, panel.view().clone()));
        // Paint the handle after the panel so it sits above panel content.
        element = element.child(content);
        if show_handle {
            if let Some(handle) = self.handle(region, size, frame, cx) {
                element = element.child(handle);
            }
        }
        Some(element.into_any_element())
    }
}
