//! The seam between a table and the data it shows.
//!
//! Responsibility: let the application supply the row count and the content of
//! each cell, so the table depends on this trait and not on an app type.

use gpui::{AnyElement, App, SharedString, Window};

/// Supplies rows and cells to a [`Table`](super::Table).
pub trait TableDelegate {
    /// Number of rows.
    fn row_count(&self) -> usize;

    /// The content of the cell at `row` and `column` (both zero-based).
    /// Called only for rows near the viewport.
    fn cell(&self, row: usize, column: usize, window: &mut Window, cx: &mut App) -> AnyElement;

    /// An id that follows the data, not the position, so a row keeps its
    /// identity when the table is sorted. Default: the row index.
    fn row_id(&self, row: usize) -> SharedString {
        row.to_string().into()
    }

    /// The text screen readers speak for a row, for example a name. A row
    /// with no label is announced by its cells. Default: none.
    fn row_label(&self, _row: usize) -> Option<SharedString> {
        None
    }
}
