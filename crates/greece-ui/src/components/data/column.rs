//! Table columns and sort state.
//!
//! Responsibility: describe the columns of a table (size rules, alignment,
//! sortability) and the sort order a caller holds. Pure data: no drawing.
//!
//! Sizes are in design pixels of the default scale. A column starts at `width`,
//! grows in proportion to `flex` when the table has spare room, and shrinks
//! (only when `flex` is above zero) down to `min` when it has too little.

use gpui::SharedString;

use crate::msg::Msg;

/// Horizontal alignment of a column's header and cells.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Align {
    /// Start edge. The default.
    #[default]
    Start,
    /// Centered.
    Center,
    /// End edge, for numbers.
    End,
}

/// Direction of a sort.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SortDirection {
    /// Smallest first.
    Ascending,
    /// Largest first.
    Descending,
}

impl SortDirection {
    /// The other direction.
    pub fn reversed(self) -> Self {
        match self {
            Self::Ascending => Self::Descending,
            Self::Descending => Self::Ascending,
        }
    }

    /// Message key that names the direction for assistive technology.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Ascending => "greece-table-sorted-ascending",
            Self::Descending => "greece-table-sorted-descending",
        }
    }
}

/// The sort order of a table: one column and a direction. Held by the caller.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SortState {
    /// Index of the sorted column.
    pub column: usize,
    /// Direction of the sort.
    pub direction: SortDirection,
}

impl SortState {
    /// The order after the header of `column` is activated while the order
    /// is `current`: the same column flips direction, another starts ascending.
    pub fn after_click(current: Option<SortState>, column: usize) -> SortState {
        match current {
            Some(state) if state.column == column => SortState {
                column,
                direction: state.direction.reversed(),
            },
            _ => SortState {
                column,
                direction: SortDirection::Ascending,
            },
        }
    }
}

/// One column of a [`Table`](super::Table).
#[derive(Clone, Debug)]
pub struct ColumnSpec {
    pub(crate) id: SharedString,
    pub(crate) title: Msg,
    pub(crate) width: f32,
    pub(crate) min: f32,
    pub(crate) flex: f32,
    pub(crate) sortable: bool,
    pub(crate) align: Align,
}

/// Width of a column until told otherwise, in design pixels.
const DEFAULT_WIDTH: f32 = 120.0;
/// Narrowest a column may be squeezed, in design pixels. Keeps the header
/// sort glyph and a few characters visible.
const DEFAULT_MIN: f32 = 48.0;

impl ColumnSpec {
    /// A column named `id` (stable, used in element ids) with a header `title`.
    pub fn new(id: impl Into<SharedString>, title: impl Into<Msg>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            width: DEFAULT_WIDTH,
            min: DEFAULT_MIN,
            flex: 0.0,
            sortable: false,
            align: Align::Start,
        }
    }

    /// Preferred width in design pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self.min = self.min.min(width);
        self
    }

    /// Smallest width in design pixels.
    pub fn min(mut self, min: f32) -> Self {
        self.min = min;
        self
    }

    /// Share of spare room this column takes. Zero keeps the width fixed.
    pub fn flex(mut self, flex: f32) -> Self {
        self.flex = flex.max(0.0);
        self
    }

    /// Lets a header click ask for a sort by this column.
    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    /// Aligns the header and the cells.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }
}

/// Sum of the smallest widths of `columns`: the width below which the table
/// scrolls sideways.
pub(crate) fn min_total(columns: &[ColumnSpec]) -> f32 {
    columns.iter().map(|c| c.min.min(c.width)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicking_the_sorted_column_flips_and_another_starts_ascending() {
        let first = SortState::after_click(None, 2);
        assert_eq!(first.direction, SortDirection::Ascending);
        let flipped = SortState::after_click(Some(first), 2);
        assert_eq!(flipped.direction, SortDirection::Descending);
        let other = SortState::after_click(Some(flipped), 0);
        assert_eq!((other.column, other.direction), (0, SortDirection::Ascending));
    }

    #[test]
    fn min_never_exceeds_width() {
        let col = ColumnSpec::new("a", "t").width(20.0);
        assert!(col.min <= 20.0);
        assert_eq!(min_total(&[col, ColumnSpec::new("b", "t").width(100.0).min(60.0)]), 80.0);
    }
}
