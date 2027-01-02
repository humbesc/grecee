//! Level `row`: leading, label and trailing cells with the row tint (design 2.6).

use gpui::prelude::*;
use gpui::{AnyElement, App, Div, Window, div, px};

use super::chosen::{ChosenMark, Semantics, Tri};
use super::control::ControlData;
use super::frame::FrameData;
use super::pressable::{PressData, Pressable};
use crate::blocks::motion::Transitions;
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
    /// Paint the row tint (hover and active). Default true.
    pub tint: bool,
    /// Table mode: these cells replace leading, label cell and trailing, and
    /// the row adds no gap or side padding, so the caller owns the columns.
    /// The label stays the accessible name.
    pub cells: Option<Vec<AnyElement>>,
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
        let mut press = PressData::new(control);
        press.control.frame.transitions = Transitions::chosen();
        Self {
            press,
            mark: None,
            active: false,
            leading: None,
            label: label.into(),
            trailing: None,
            position: None,
            tint: true,
            cells: None,
        }
    }

    /// The wired row: flex row of leading, label cell and trailing, the row
    /// tint (not when disabled), state attribute, position, click, tooltip.
    /// The label is the accessible name unless one was set.
    pub fn root(&mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let control = &mut self.press.control;
        if self.tint && !control.disabled {
            RowTint::apply(&mut control.states, cx.theme(), self.active);
        }
        if control.name.is_none() {
            control.name = self.press.tooltip.clone().or_else(|| Some(self.label.clone()));
        }
        let gap = cx.theme().metrics.spacing_2;
        let mut base: Div = div().flex().flex_row().items_center();
        if self.cells.is_none() {
            base = base.gap(px(gap)).px(px(gap));
        }
        let (tint, disabled) = (self.tint, self.press.control.disabled);
        let (mark, position) = (&self.mark, self.position);
        let (leading, trailing, cells) = (self.leading.take(), self.trailing.take(), self.cells.take());
        let label = self.label.resolve();
        self.press.root_with(base, window, cx, |mut element, _cx| {
            if tint && !disabled {
                element = element.cursor_pointer();
            }
            if let Some(mark) = mark {
                element = mark.wire(element);
            }
            if let Some((index, of)) = position {
                element = element.aria_position_in_set(index).aria_size_of_set(of);
            }
            match cells {
                Some(cells) => element.children(cells),
                None => element.children(leading).child(text_cell(label)).children(trailing),
            }
        })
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

    /// Turns the row tint off (hover and active).
    fn untinted(mut self) -> Self {
        self.row_mut().tint = false;
        self
    }

    /// Table mode: the row holds exactly these cells (see [`RowData::cells`]).
    fn cells(mut self, cells: impl IntoIterator<Item = AnyElement>) -> Self {
        self.row_mut().cells = Some(cells.into_iter().collect());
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
