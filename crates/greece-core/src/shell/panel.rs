//! Type-erased panels and their spring configuration.

use gpui::{AnyView, Entity, Pixels, Render, px};

/// A type-erased panel mounted in a region.
#[derive(Clone)]
pub struct Panel {
    view: AnyView,
    inline_size: Pixels,
    open: bool,
}

impl Panel {
    /// Default inline size for a panel.
    pub const DEFAULT_INLINE_SIZE: Pixels = px(240.0);

    /// Wraps a GPUI view as a panel.
    pub fn new(view: impl Into<AnyView>) -> Self {
        Self {
            view: view.into(),
            inline_size: Self::DEFAULT_INLINE_SIZE,
            open: true,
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
