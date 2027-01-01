//! Flexible row/column container with reusable GPUI styling.
//!
//! Responsibility: hold children in a flex row or column that takes any GPUI
//! style.

use gpui::prelude::*;
use gpui::{AnyElement, App, Axis, ParentElement, Refineable, StyleRefinement, Styled, div};

use crate::Block;
use crate::blocks::prelude::*;
use crate::theme::ThemeContextExt as _;

/// A styled flex container.
///
/// `Container` implements GPUI's [`Styled`] and [`ParentElement`] traits, so
/// application style extension traits compose with `gap`, padding, alignment,
/// sizing, backgrounds, borders, radii, and children without importing GPUI
/// directly.
#[derive(IntoElement, Block)]
#[block(level = Frame)]
pub struct Container {
    base: FrameData,
    direction: Axis,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Container {
    /// Creates a horizontal flex container.
    pub fn row() -> Self {
        Self {
            base: FrameData::default(),
            direction: Axis::Horizontal,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// Creates a vertical flex container.
    pub fn column() -> Self {
        Self {
            base: FrameData::default(),
            direction: Axis::Vertical,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// Sets the flex direction.
    pub fn direction(mut self, direction: Axis) -> Self {
        self.direction = direction;
        self
    }
}

impl Styled for Container {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Container {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Container {
    fn render(self, _window: &mut gpui::Window, cx: &mut App) -> impl IntoElement {
        let mut element = paint_frame(&self.base, div().flex(), cx);
        element = match self.direction {
            Axis::Horizontal => element.flex_row(),
            Axis::Vertical => element.flex_col(),
        };
        element.style().refine(&self.style);
        element.children(self.children)
    }
}

/// Paints a frame on an element that has no surface of its own.
///
/// shortcut: `Layer::Page` (the default) means "no fill" here, because
/// `FrameData` has no "none" layer. Upgrade when the levels grow one.
pub(super) fn paint_frame<E: Styled>(frame: &FrameData, element: E, cx: &App) -> E {
    let theme = cx.theme();
    if frame.layer != Layer::Page {
        return frame.paint(element, theme, cx);
    }
    let px_of = |s: Spacing| {
        theme.metrics.spacing_px(match s {
            Spacing::S1 => 1,
            Spacing::S2 => 2,
            Spacing::S3 => 3,
            Spacing::S4 => 4,
        })
    };
    let mut element = frame.shape.apply(element, theme);
    if let Some(pad) = frame.pad {
        element = element.p(px_of(pad));
    }
    if let Some(gap) = frame.gap {
        element = element.gap(px_of(gap));
    }
    element
}
