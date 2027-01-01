//! Regions helpers for [`WorkspaceShell`].

use gpui::{Context, IntoElement, ParentElement, Pixels, Styled, div, px};
use greece_ui::{ScrollArea, ThemeContextExt};

use super::super::{Region, RegionResizer, ResizeHandleStyle};
use super::WorkspaceShell;

/// Wraps a region view in a scroll area. The shell root stays clipped, so
/// each region scrolls on its own. Keyboard handling is off: the region's own
/// content owns focus and keys.
fn scrolling(id: &'static str, view: impl IntoElement) -> ScrollArea {
    ScrollArea::new(id).keyboard(false).size_full().child(view)
}

impl WorkspaceShell {
    pub(super) fn render_center(&self) -> impl IntoElement {
        let view = self
            .regions
            .get(&Region::Center)
            .map(|panel| panel.view().clone())
            .or_else(|| self.content.clone());
        let mut center = div().flex_1().min_w_0().h_full();
        if let Some(view) = view {
            center = center.child(scrolling("greece-scroll-center", view));
        }
        center
    }

    pub(super) fn render_inline_region(
        &self,
        region: Region,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        if region == Region::Left && self.nav_active() {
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
        let id = match region {
            Region::Left => "greece-scroll-left",
            _ => "greece-scroll-right",
        };
        let content = div()
            .flex_none()
            .overflow_hidden()
            .child(scrolling(id, panel.view().clone()));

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
        let style = ResizeHandleStyle::from_theme(cx.theme());
        self.resizer.resize_handle_with_style(
            region,
            start_size,
            style,
            move |size, _window, cx| {
                let _ = shell.update(cx, |shell, cx| {
                    if shell.resize_region(region, size).is_some() {
                        cx.notify();
                    }
                });
            },
        )
    }

    /// Renders an overlay at its resolved resized size.
    ///
    /// Overlay regions share the same resize handles as inline regions. The
    /// shared handle places itself on the inner edge (Right for Left, Left for
    /// Right), inside the overlay wrapper and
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
            Region::Center | Region::Floating => element.inset_0(),
        };
        // Clip panel content to the overlay, but keep the wrapper's overflow
        // visible so a zero-sized overlay still exposes its resize handle.
        let id = match region {
            Region::Left => "greece-scroll-overlay-left",
            _ => "greece-scroll-overlay-right",
        };
        let content = div()
            .size_full()
            .overflow_hidden()
            .child(scrolling(id, panel.view().clone()));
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
