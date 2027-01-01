//! Regions helpers for [`WorkspaceShell`].

use gpui::{Context, IntoElement, ParentElement, Pixels, Styled, div, px};

use super::super::{Region, RegionResizer};
use super::WorkspaceShell;

impl WorkspaceShell {
    pub(super) fn render_center(&self) -> impl IntoElement {
        let view = self
            .regions
            .get(&Region::Center)
            .map(|panel| panel.view().clone())
            .or_else(|| self.content.clone());
        let mut center = div().flex_1().min_w_0().h_full();
        if let Some(view) = view {
            center = center.child(view);
        }
        center
    }

    pub(super) fn render_inline_region(
        &self,
        region: Region,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        if region == Region::Left && self.nav_active()
            || region == Region::Top && self.bar_top_visible
            || region == Region::Bottom && self.bar_bottom_visible
        {
            return None;
        }
        let panel = self.regions.get(&region)?;
        let behavior = self.effective_behavior(region, self.app_width);
        if behavior.is_hidden() || behavior.is_overlay() {
            return None;
        }

        let size = self.current_inline_size(region);
        let show_handle = self.resize_handle_visible(region, self.room);
        if size <= px(0.0) && !show_handle {
            return None;
        }

        let handle_size = if show_handle {
            RegionResizer::HANDLE_SIZE
        } else {
            px(0.0)
        };
        let content_size = (size - handle_size).max(px(0.0));
        let content = div()
            .flex_none()
            .overflow_hidden()
            .child(panel.view().clone());

        match region {
            Region::Left => {
                let mut wrapper = div()
                    .relative()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .w(size)
                    .h_full()
                    .child(content.w(content_size).h_full());
                if show_handle {
                    if let Some(handle) = self.render_resize_handle(region, size, cx) {
                        wrapper = wrapper.child(handle);
                    }
                }
                Some(wrapper)
            }
            Region::Right => {
                let mut wrapper = div()
                    .relative()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .flex_none()
                    .w(size)
                    .h_full()
                    .child(content.w(content_size).h_full());
                if show_handle {
                    if let Some(handle) = self.render_resize_handle(region, size, cx) {
                        wrapper = wrapper.child(handle);
                    }
                }
                Some(wrapper)
            }
            Region::Top => {
                let mut wrapper = div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .w_full()
                    .h(size)
                    .child(content.h(content_size).w_full());
                if show_handle {
                    if let Some(handle) = self.render_resize_handle(region, size, cx) {
                        wrapper = wrapper.child(handle);
                    }
                }
                Some(wrapper)
            }
            Region::Bottom => {
                let mut wrapper = div()
                    .relative()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .flex_none()
                    .w_full()
                    .h(size)
                    .child(content.h(content_size).w_full());
                if show_handle {
                    if let Some(handle) = self.render_resize_handle(region, size, cx) {
                        wrapper = wrapper.child(handle);
                    }
                }
                Some(wrapper)
            }
            Region::Center | Region::Floating => None,
        }
    }

    pub(super) fn render_resize_handle(
        &self,
        region: Region,
        start_size: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let shell = cx.weak_entity();
        self.resizer
            .resize_handle(region, start_size, move |size, _window, cx| {
                let _ = shell.update(cx, |shell, cx| {
                    if shell.resize_region(region, size).is_some() {
                        cx.notify();
                    }
                });
            })
    }

    /// Renders an overlay at its resolved resized size.
    ///
    /// Overlay regions share the same resize handles as inline regions. The
    /// shared handle places itself on the inner edge (Right for Left, Left for
    /// Right, Bottom for Top, Top for Bottom), inside the overlay wrapper and
    /// above the panel content so the overlay can be dragged back to inline.
    pub(super) fn render_overlay_region(
        &self,
        region: Region,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let panel = self.regions.get(&region)?;
        let behavior = self.effective_behavior(region, self.app_width);
        if behavior.is_hidden() || !behavior.is_overlay() || !panel.is_open() {
            return None;
        }

        let size = self.current_overlay_size(region);
        let show_handle = self.resize_handle_visible(region, self.room);
        if size <= px(0.0) && !show_handle {
            return None;
        }

        let mut element = div().absolute();
        element = match region {
            Region::Left => element.left_0().top_0().bottom_0().w(size),
            Region::Right => element.right_0().top_0().bottom_0().w(size),
            Region::Top => element.left_0().right_0().top_0().h(size),
            Region::Bottom => element.left_0().right_0().bottom_0().h(size),
            Region::Center | Region::Floating => element.inset_0(),
        };
        // Clip panel content to the overlay, but keep the wrapper's overflow
        // visible so a zero-sized overlay still exposes its resize handle.
        let content = div()
            .size_full()
            .overflow_hidden()
            .child(panel.view().clone());
        // Paint the handle after the panel so it sits above panel content.
        element = element.child(content);
        if show_handle {
            if let Some(handle) = self.render_resize_handle(region, size, cx) {
                element = element.child(handle);
            }
        }
        Some(element)
    }

    pub(super) fn render_floating(&self) -> Option<impl IntoElement> {
        let panel = self.regions.get(&Region::Floating)?;
        if self.behaviors.get(Region::Floating, self.room).is_hidden() || !panel.is_open() {
            return None;
        }
        Some(div().absolute().inset_0().child(panel.view().clone()))
    }
}
