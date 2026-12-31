//! Type-erased panels and their spring configuration.

use gpui::{AnyView, Entity, Pixels, Render, px};

/// Clamps an inline size to nonnegative panel bounds.
///
/// When `max` is present and smaller than `min`, `min` wins so the result is
/// always a valid size.
pub(super) fn clamp_inline_size(size: Pixels, min: Pixels, max: Option<Pixels>) -> Pixels {
    let min = min.max(px(0.0));
    let size = size.max(px(0.0));
    match max.map(|max| max.max(min)) {
        Some(max) => size.clamp(min, max),
        None => size.max(min),
    }
}

/// A type-erased panel mounted in a region.
#[derive(Clone)]
pub struct Panel {
    view: AnyView,
    inline_size: Pixels,
    open: bool,
    resizable: bool,
    min_inline_size: Pixels,
    max_inline_size: Option<Pixels>,
}

impl Panel {
    /// Default inline size for a panel.
    pub const DEFAULT_INLINE_SIZE: Pixels = px(240.0);
    /// Default minimum inline size for a resizable panel.
    pub const DEFAULT_MIN_INLINE_SIZE: Pixels = px(0.0);
    /// Default maximum inline size for a panel: unbounded.
    pub const DEFAULT_MAX_INLINE_SIZE: Option<Pixels> = None;

    /// Wraps a GPUI view as a panel.
    pub fn new(view: impl Into<AnyView>) -> Self {
        Self {
            view: view.into(),
            inline_size: Self::DEFAULT_INLINE_SIZE,
            open: true,
            resizable: true,
            min_inline_size: Self::DEFAULT_MIN_INLINE_SIZE,
            max_inline_size: Self::DEFAULT_MAX_INLINE_SIZE,
        }
    }

    /// Sets the panel's desired inline size.
    pub fn inline_size(mut self, inline_size: Pixels) -> Self {
        self.inline_size = inline_size;
        self
    }

    /// Sets whether the panel is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Sets whether the user can drag the region's resize handle.
    ///
    /// Panels are resizable by default. A non-resizable panel keeps its
    /// current size and does not show a handle.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Sets the minimum inline size used when dragging the region.
    ///
    /// Negative values are treated as zero.
    pub fn min_inline_size(mut self, min_inline_size: Pixels) -> Self {
        self.min_inline_size = min_inline_size.max(px(0.0));
        self
    }

    /// Sets the maximum inline size used when dragging the region.
    ///
    /// Pass `None` to leave the size unbounded. Negative values are treated as
    /// zero. If the maximum is smaller than the minimum, the minimum wins.
    pub fn max_inline_size(mut self, max_inline_size: impl Into<Option<Pixels>>) -> Self {
        self.max_inline_size = max_inline_size
            .into()
            .map(|max_inline_size| max_inline_size.max(px(0.0)));
        self
    }

    /// The panel's view.
    pub fn view(&self) -> &AnyView {
        &self.view
    }

    /// The panel's desired inline size.
    pub fn desired_inline_size(&self) -> Pixels {
        self.inline_size
    }

    /// Whether the panel is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the user can resize the region containing this panel.
    pub fn is_resizable(&self) -> bool {
        self.resizable
    }

    /// Minimum inline size applied while resizing.
    pub fn min_inline_size_value(&self) -> Pixels {
        self.min_inline_size
    }

    /// Maximum inline size applied while resizing, or `None` when unbounded.
    pub fn max_inline_size_value(&self) -> Option<Pixels> {
        self.max_inline_size
    }

    /// Clamps `size` to this panel's resize bounds.
    pub fn clamp_inline_size(&self, size: Pixels) -> Pixels {
        clamp_inline_size(size, self.min_inline_size, self.max_inline_size)
    }

    /// Sets the open state without notifying the shell.
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }
}

impl<V: Render> From<Entity<V>> for Panel {
    fn from(entity: Entity<V>) -> Self {
        Self::new(entity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, IntoElement, TestAppContext, Window, div};

    struct Marker;

    impl Render for Marker {
        fn render(
            &mut self,
            _window: &mut Window,
            _cx: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            div()
        }
    }

    #[test]
    fn clamping_respects_bounds_and_nonnegative_sizes() {
        assert_eq!(clamp_inline_size(px(-10.0), px(0.0), None), px(0.0));
        assert_eq!(clamp_inline_size(px(40.0), px(80.0), None), px(80.0));
        assert_eq!(
            clamp_inline_size(px(400.0), px(80.0), Some(px(320.0))),
            px(320.0)
        );
        assert_eq!(
            clamp_inline_size(px(200.0), px(80.0), Some(px(320.0))),
            px(200.0)
        );
        // An inverted range resolves to its minimum.
        assert_eq!(
            clamp_inline_size(px(150.0), px(300.0), Some(px(200.0))),
            px(300.0)
        );
    }

    #[gpui::test]
    fn resize_configuration_defaults_and_builders(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let default = Panel::new(cx.new(|_| Marker));
            assert_eq!(default.desired_inline_size(), Panel::DEFAULT_INLINE_SIZE);
            assert!(default.is_resizable());
            assert_eq!(default.min_inline_size_value(), px(0.0));
            assert_eq!(default.max_inline_size_value(), None);

            let configured = Panel::new(cx.new(|_| Marker))
                .inline_size(px(220.0))
                .resizable(false)
                .min_inline_size(px(120.0))
                .max_inline_size(px(320.0));
            assert!(!configured.is_resizable());
            assert_eq!(configured.min_inline_size_value(), px(120.0));
            assert_eq!(configured.max_inline_size_value(), Some(px(320.0)));
            assert_eq!(configured.clamp_inline_size(px(40.0)), px(120.0));
            assert_eq!(configured.clamp_inline_size(px(500.0)), px(320.0));

            let unbounded = Panel::new(cx.new(|_| Marker))
                .max_inline_size(px(320.0))
                .max_inline_size(None);
            assert_eq!(unbounded.max_inline_size_value(), None);
        });
    }
}

/// Spring parameters for panel open/close transitions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelSpring {
    /// Spring stiffness.
    pub stiffness: f32,
    /// Spring damping.
    pub damping: f32,
}

impl Default for PanelSpring {
    fn default() -> Self {
        // Near-critical damping for a unit mass.
        Self {
            stiffness: 170.0,
            damping: 26.0,
        }
    }
}

impl PanelSpring {
    /// Creates spring parameters.
    pub const fn new(stiffness: f32, damping: f32) -> Self {
        Self { stiffness, damping }
    }
}
