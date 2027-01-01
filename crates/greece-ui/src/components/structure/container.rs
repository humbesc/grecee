//! Flexible row/column container with reusable GPUI styling.
//!
//! Responsibility: hold children in a flex row or column that takes any GPUI
//! style.

use gpui::prelude::*;
use gpui::{AnyElement, Axis, ParentElement, Refineable, StyleRefinement, Styled, div};

/// A styled flex container.
///
/// `Container` implements GPUI's [`Styled`] and [`ParentElement`] traits, so
/// application style extension traits compose with `gap`, padding, alignment,
/// sizing, backgrounds, borders, radii, and children without importing GPUI
/// directly.
#[derive(IntoElement)]
pub struct Container {
    direction: Axis,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Container {
    /// Creates a horizontal flex container.
    pub fn row() -> Self {
        Self {
            direction: Axis::Horizontal,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// Creates a vertical flex container.
    pub fn column() -> Self {
        Self {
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
    fn render(self, _window: &mut gpui::Window, _cx: &mut gpui::App) -> impl IntoElement {
        let mut element = div().flex();
        element = match self.direction {
            Axis::Horizontal => element.flex_row(),
            Axis::Vertical => element.flex_col(),
        };
        element.style().refine(&self.style);
        element.children(self.children)
    }
}
