//! Layout context published by shells.
//!
//! Every shell publishes a [`LayoutContext`] global each frame. Screens and
//! panels read it through the [`GpuiContextExt`] extension methods
//! (`cx.layout()` and `cx.room()`).

use crate::io::Io;
use crate::room::{AppWidth, Room};
use crate::store::Store;
use crate::toast::ToastHandle;
use gpui::{App, Context, Edges, Entity, Global, Pixels, px};

/// Geometry and navigation state for the active shell's content area.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutContext {
    /// Width class of the full application viewport.
    pub app_width: AppWidth,
    /// Width class of the content area.
    pub room: Room,
    /// Width of the content area after subtracting active panels.
    pub content_width: Pixels,
    /// Space reserved by each active panel.
    pub safe_insets: Edges<Pixels>,
    /// Whether the router can move to an earlier entry.
    pub can_go_back: bool,
    /// Whether the router can move to a later entry.
    pub can_go_forward: bool,
}

impl Default for LayoutContext {
    fn default() -> Self {
        Self {
            app_width: AppWidth::Narrow,
            room: Room::Narrow,
            content_width: px(0.0),
            safe_insets: Edges::default(),
            can_go_back: false,
            can_go_forward: false,
        }
    }
}

impl Global for LayoutContext {}

impl LayoutContext {
    /// Creates a layout context from its parts.
    ///
    /// `app_width` defaults to [`AppWidth::Narrow`]; shells that measure the
    /// viewport should call [`LayoutContext::with_app_width`].
    pub fn new(
        room: Room,
        content_width: Pixels,
        safe_insets: Edges<Pixels>,
        can_go_back: bool,
        can_go_forward: bool,
    ) -> Self {
        Self {
            app_width: AppWidth::Narrow,
            room,
            content_width,
            safe_insets,
            can_go_back,
            can_go_forward,
        }
    }

    /// Sets the full-application width class.
    pub fn with_app_width(mut self, app_width: AppWidth) -> Self {
        self.app_width = app_width;
        self
    }

    /// Publishes this context as the global for `cx`.
    pub fn publish(&self, cx: &mut App) {
        cx.set_global(self.clone());
    }
}

/// Registers a default [`LayoutContext`] global.
pub fn init(cx: &mut App) {
    cx.set_global(LayoutContext::default());
}

/// Context extensions provided by Greece.
///
/// Implemented for [`App`] and GPUI's entity [`Context`], so the same calls
/// work in free functions and inside entity updates. Future framework
/// extensions (`cx.store()`, `cx.io()`, `cx.theme()`) follow this pattern.
pub trait GpuiContextExt {
    /// Reads the active [`LayoutContext`] global.
    fn layout(&self) -> &LayoutContext;

    /// Reads the active content-area [`Room`].
    fn room(&self) -> Room {
        self.layout().room
    }

    /// Reads the active full-application [`AppWidth`].
    fn app_width(&self) -> AppWidth {
        self.layout().app_width
    }

    /// Returns the registered store entity for `S`.
    fn store<S: Store>(&self) -> Entity<S>;

    /// Returns the async bridge.
    fn io(&self) -> Io;

    /// Returns the global toast handle.
    fn toasts(&self) -> ToastHandle;
}

impl GpuiContextExt for App {
    fn layout(&self) -> &LayoutContext {
        self.global::<LayoutContext>()
    }

    fn store<S: Store>(&self) -> Entity<S> {
        S::global(self)
    }

    fn io(&self) -> Io {
        Io::global(self)
    }

    fn toasts(&self) -> ToastHandle {
        ToastHandle::global(self)
    }
}

impl<T: 'static> GpuiContextExt for Context<'_, T> {
    fn layout(&self) -> &LayoutContext {
        self.global::<LayoutContext>()
    }

    fn store<S: Store>(&self) -> Entity<S> {
        S::global(self)
    }

    fn io(&self) -> Io {
        Io::global(self)
    }

    fn toasts(&self) -> ToastHandle {
        ToastHandle::global(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::AppContext;

    #[test]
    fn default_layout_context_is_empty() {
        let layout = LayoutContext::default();
        assert_eq!(layout.app_width, AppWidth::Narrow);
        assert_eq!(layout.room, Room::Narrow);
        assert_eq!(layout.content_width, px(0.0));
        assert_eq!(layout.safe_insets, Edges::default());
        assert!(!layout.can_go_back);
        assert!(!layout.can_go_forward);
    }

    #[gpui::test]
    fn cx_layout_reads_the_published_global(cx: &mut gpui::TestAppContext) {
        let entity = cx.update(|cx| {
            init(cx);
            LayoutContext::new(
                Room::Wide,
                px(900.0),
                Edges {
                    top: px(0.0),
                    right: px(24.0),
                    bottom: px(0.0),
                    left: px(24.0),
                },
                true,
                false,
            )
            .publish(cx);
            cx.new(|_| ())
        });

        cx.update(|cx| {
            assert_eq!(cx.room(), Room::Wide);
            assert_eq!(cx.layout().content_width, px(900.0));
            assert!(cx.layout().can_go_back);
            assert!(!cx.layout().can_go_forward);

            entity.update(cx, |_, cx| {
                assert_eq!(cx.room(), Room::Wide);
                assert_eq!(cx.layout().safe_insets.left, px(24.0));
            });
        });
    }
}
