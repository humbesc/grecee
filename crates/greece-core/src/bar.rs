//! Screen-provided top and bottom bar content.
//!
//! Bars have three slots (Left, Center, Right). The shell injects its own
//! controls around the screen content and keeps them visible while optional
//! screen items collapse into an overflow affordance.

use crate::nav::NavIcon;
use crate::room::AppWidth;
use gpui::{AnyView, Entity, Pixels, Render, px};
use std::collections::BTreeMap;

/// One screen-provided bar item.
#[derive(Clone)]
pub struct BarItem {
    /// Rendered content.
    pub view: AnyView,
    /// When true the item remains visible even in overflow mode.
    pub always_visible: bool,
    /// Estimated width used when deciding whether the center minimum fits.
    pub width: Option<Pixels>,
}

impl BarItem {
    /// Wraps a renderable view as a replaceable bar item.
    pub fn new(view: impl Into<AnyView>) -> Self {
        Self {
            view: view.into(),
            always_visible: false,
            width: None,
        }
    }

    /// Keeps this item visible when other items move into overflow.
    pub fn always_visible(mut self, always_visible: bool) -> Self {
        self.always_visible = always_visible;
        self
    }

    /// Sets the width estimate used by the shell's overflow calculation.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub(crate) fn estimated_width(&self) -> Pixels {
        self.width.unwrap_or(px(120.0))
    }
}

impl<V: Render> From<Entity<V>> for BarItem {
    fn from(entity: Entity<V>) -> Self {
        Self::new(entity)
    }
}

impl From<AnyView> for BarItem {
    fn from(view: AnyView) -> Self {
        Self::new(view)
    }
}

/// Screen-defined overflow icon and replacement content.
#[derive(Clone)]
pub struct BarOverflow {
    /// Icon shown when optional items do not fit.
    pub icon: NavIcon,
    /// Content shown while the overflow state is active.
    pub content: AnyView,
}

impl BarOverflow {
    /// Creates an overflow affordance from an icon and replacement view.
    pub fn new(icon: impl Into<NavIcon>, content: impl Into<AnyView>) -> Self {
        Self {
            icon: icon.into(),
            content: content.into(),
        }
    }
}

/// Content for a screen's footing row.
#[derive(Clone)]
pub struct BarContent {
    left: Vec<BarItem>,
    center: Vec<BarItem>,
    right: Vec<BarItem>,
    center_min_width: Pixels,
    center_min_widths: BTreeMap<AppWidth, Pixels>,
    overflow: Option<BarOverflow>,
    height: Pixels,
}

impl Default for BarContent {
    fn default() -> Self {
        Self {
            left: Vec::new(),
            center: Vec::new(),
            right: Vec::new(),
            center_min_width: px(0.0),
            center_min_widths: BTreeMap::new(),
            overflow: None,
            height: px(36.0),
        }
    }
}

impl BarContent {
    /// Creates an empty bar.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a Left item.
    pub fn left(mut self, item: impl Into<BarItem>) -> Self {
        self.left.push(item.into());
        self
    }

    /// Adds a Center item.
    pub fn center(mut self, item: impl Into<BarItem>) -> Self {
        self.center.push(item.into());
        self
    }

    /// Adds a Right item.
    pub fn right(mut self, item: impl Into<BarItem>) -> Self {
        self.right.push(item.into());
        self
    }

    /// Sets the minimum width reserved for the center slot.
    pub fn center_min_width(mut self, width: Pixels) -> Self {
        self.center_min_width = width.max(px(0.0));
        self
    }

    /// Sets a per-[`AppWidth`] center minimum.
    pub fn center_min_width_at(mut self, app_width: AppWidth, width: Pixels) -> Self {
        self.center_min_widths.insert(app_width, width.max(px(0.0)));
        self
    }

    /// Sets the screen-defined overflow affordance.
    pub fn overflow(mut self, overflow: BarOverflow) -> Self {
        self.overflow = Some(overflow);
        self
    }

    /// Sets the bar's inline height.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = height.max(px(0.0));
        self
    }

    /// Left items in declaration order.
    pub fn left_items(&self) -> &[BarItem] {
        &self.left
    }

    /// Center items in declaration order.
    pub fn center_items(&self) -> &[BarItem] {
        &self.center
    }

    /// Right items in declaration order.
    pub fn right_items(&self) -> &[BarItem] {
        &self.right
    }

    /// Overflow affordance, when supplied.
    pub fn overflow_content(&self) -> Option<&BarOverflow> {
        self.overflow.as_ref()
    }

    /// Center minimum for `app_width`.
    pub fn center_min_for(&self, app_width: AppWidth) -> Pixels {
        self.center_min_widths
            .get(&app_width)
            .or_else(|| self.center_min_widths.get(&app_width.classic()))
            .copied()
            .unwrap_or(self.center_min_width)
    }

    /// Inline height used by the shell.
    pub fn inline_height(&self) -> Pixels {
        self.height
    }

    /// True when the screen supplied any slot content or overflow content.
    pub fn has_content(&self) -> bool {
        !self.left.is_empty()
            || !self.center.is_empty()
            || !self.right.is_empty()
            || self.overflow.is_some()
    }

    /// True when all slots are empty and there is no overflow affordance.
    pub fn is_empty(&self) -> bool {
        !self.has_content()
    }
}
