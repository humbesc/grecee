//! Level `row`: leading, label and trailing cells with the row tint (design 2.6).

use gpui::prelude::*;
use gpui::{AnyElement, App, Div, Window, div, px};

use super::chosen::{ChosenMark, Semantics, Tri, press_tail};
use super::control::ControlData;
use super::frame::FrameData;
use super::pressable::{PressData, Pressable};
use crate::blocks::visual::{RowTint, text_cell};
use crate::msg::Msg;
use crate::theme::ThemeContextExt;

/// Data of a row.
pub struct RowData {
    /// The pressable level.
    pub press: PressData,
    /// Chosen state, when the row can be selected.
    pub mark: Option<ChosenMark>,
    /// Paint the active tint at rest.
    pub active: bool,
    /// Cell before the label.
    pub leading: Option<AnyElement>,
    /// The label, in a `text_cell`.
    pub label: Msg,
    /// Cell after the label.
    pub trailing: Option<AnyElement>,
    /// `(index, of)`, 1-based, for `aria_position_in_set`.
    pub position: Option<(usize, usize)>,
}

impl AsMut<RowData> for RowData {
    fn as_mut(&mut self) -> &mut RowData {
        self
    }
}

impl AsMut<PressData> for RowData {
    fn as_mut(&mut self) -> &mut PressData {
        &mut self.press
    }
}

impl AsMut<ControlData> for RowData {
    fn as_mut(&mut self) -> &mut ControlData {
        &mut self.press.control
    }
}

impl AsMut<FrameData> for RowData {
    fn as_mut(&mut self) -> &mut FrameData {
        &mut self.press.control.frame
    }
}

impl RowData {
    /// An empty row with the given label.
    pub fn new(control: ControlData, label: impl Into<Msg>) -> Self {
        Self {
            press: PressData::new(control),
            mark: None,
            active: false,
            leading: None,
            label: label.into(),
            trailing: None,
            position: None,
        }
    }

    /// The wired row: flex row of leading, label cell and trailing, the row
    /// tint (not when disabled), state attribute, position, click, tooltip.
    /// The label is the accessible name unless one was set.
    pub fn root(&mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let control = &mut self.press.control;
        if control.name.is_none() {
            control.name = self.press.tooltip.clone().or_else(|| Some(self.label.clone()));
        }
        let gap = cx.theme().metrics.spacing_2;
        let base: Div = div().flex().flex_row().items_center().gap(px(gap)).px(px(gap));
        let mut element = control.wire(base, window, cx);
        if !control.disabled {
            element = RowTint::apply(element.cursor_pointer(), cx.theme(), self.active);
        }
        if let Some(mark) = &self.mark {
            element = mark.wire(element);
        }
        if let Some((index, of)) = self.position {
            element = element.aria_position_in_set(index).aria_size_of_set(of);
        }
        let element = element
            .children(self.leading.take())
            .child(text_cell(self.label.resolve()))
            .children(self.trailing.take());
        press_tail(&mut self.press, element)
    }
}

/// Builders of the row level. Implemented by `#[derive(Block)]`.
pub trait Row: Pressable {
    /// Accessor to the row data.
    fn row_mut(&mut self) -> &mut RowData;

    /// Sets the cell before the label.
    fn leading(mut self, cell: impl IntoElement) -> Self {
        self.row_mut().leading = Some(cell.into_any_element());
        self
    }

    /// Sets the label.
    fn label(mut self, label: impl Into<Msg>) -> Self {
        self.row_mut().label = label.into();
        self
    }

    /// Sets the cell after the label.
    fn trailing(mut self, cell: impl IntoElement) -> Self {
        self.row_mut().trailing = Some(cell.into_any_element());
        self
    }

    /// Marks the row selected or not (`aria_selected`).
    fn selected(mut self, on: bool) -> Self {
        self.row_mut().mark = Some(ChosenMark { state: Tri::from(on), semantics: Semantics::Select });
        self
    }

    /// Paints the active tint at rest.
    fn active(mut self, on: bool) -> Self {
        self.row_mut().active = on;
        self
    }

    /// Sets the position in a set of `of` (1-based `index`).
    fn position(mut self, index: usize, of: usize) -> Self {
        self.row_mut().position = Some((index, of));
        self
    }
}
