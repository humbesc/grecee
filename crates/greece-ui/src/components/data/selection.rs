//! Row selection and keyboard navigation of a table.
//!
//! Responsibility: the pure rules that turn a key or a click into a new cursor
//! row and a new set of selected rows. No drawing and no GPUI types.
//!
//! Keys: Up, Down, Page Up, Page Down, Home and End move the cursor. With Shift
//! they extend the selection (multi mode). Space toggles the cursor row, Ctrl
//! (or Command) and A select all, Enter activates the cursor row. In single
//! mode the selection follows the cursor.
//!
//! shortcut: rows are selected by index, so the caller clears or remaps the
//! selection when it re-sorts or filters; upgrade to stable ids if a demand
//! for selection that survives sorting appears.

use std::collections::BTreeSet;

use gpui::Modifiers;

use crate::blocks::{Axis, KeyIntent, TextDir};

/// How many rows may be selected.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SelectionMode {
    /// Rows cannot be selected.
    None,
    /// One row at a time, following the cursor.
    #[default]
    Single,
    /// Any number of rows.
    Multi,
}

/// The selected rows, held by the caller.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Selection {
    rows: BTreeSet<usize>,
    anchor: Option<usize>,
}

impl Selection {
    /// Nothing selected.
    pub fn none() -> Self {
        Self::default()
    }

    /// Only `row` selected.
    pub fn only(row: usize) -> Self {
        Self {
            rows: BTreeSet::from([row]),
            anchor: Some(row),
        }
    }

    /// Whether `row` is selected.
    pub fn contains(&self, row: usize) -> bool {
        self.rows.contains(&row)
    }

    /// Number of selected rows.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether no row is selected.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Selected rows in ascending order.
    pub fn rows(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.iter().copied()
    }

    fn toggled(&self, row: usize) -> Self {
        let mut rows = self.rows.clone();
        if !rows.remove(&row) {
            rows.insert(row);
        }
        Self {
            rows,
            anchor: Some(row),
        }
    }

    /// Rows from the anchor to `row`, both included.
    fn ranged(&self, row: usize) -> Self {
        let anchor = self.anchor.unwrap_or(row);
        let (lo, hi) = (anchor.min(row), anchor.max(row));
        Self {
            rows: (lo..=hi).collect(),
            anchor: Some(anchor),
        }
    }

    fn all(count: usize) -> Self {
        Self {
            rows: (0..count).collect(),
            anchor: (count > 0).then_some(0),
        }
    }
}

/// A key the table understands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TableKey {
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    SelectAll,
    Toggle,
    Activate,
}

impl TableKey {
    /// The table key for a GPUI key name and modifiers, or `None` if it is not one.
    ///
    /// Movement and activation come from [`KeyIntent`]; select-all and toggle
    /// are table-only and stay here.
    pub(crate) fn parse(name: &str, mods: Modifiers, secondary: bool) -> Option<Self> {
        match (name, secondary) {
            ("a", true) => return Some(Self::SelectAll),
            ("space", false) => return Some(Self::Toggle),
            _ => {}
        }
        Some(match KeyIntent::from_key(name, mods, Axis::Vertical, TextDir::Ltr)? {
            KeyIntent::Prev => Self::Up,
            KeyIntent::Next => Self::Down,
            KeyIntent::PagePrev => Self::PageUp,
            KeyIntent::PageNext => Self::PageDown,
            KeyIntent::First => Self::Home,
            KeyIntent::Last => Self::End,
            KeyIntent::Activate => Self::Activate,
            _ => return None,
        })
    }
}

/// What a key did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Step {
    /// The cursor row after the key.
    pub cursor: Option<usize>,
    /// The selection after the key.
    pub selection: Selection,
    /// The cursor row was activated.
    pub activate: Option<usize>,
}

/// The inputs of [`step`] that do not change between keys.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Grid {
    pub count: usize,
    pub page: usize,
    pub mode: SelectionMode,
}

/// Applies `key` (with Shift held when `extend`) to the cursor and selection.
pub(crate) fn step(
    key: TableKey,
    extend: bool,
    cursor: Option<usize>,
    selection: &Selection,
    grid: Grid,
) -> Step {
    let keep = |cursor| Step {
        cursor,
        selection: selection.clone(),
        activate: None,
    };
    if grid.count == 0 {
        return keep(None);
    }
    let last = grid.count - 1;
    let page = grid.page.max(1);
    let target = match key {
        TableKey::Up => Some(cursor.map_or(last, |c| c.saturating_sub(1))),
        TableKey::Down => Some(cursor.map_or(0, |c| (c + 1).min(last))),
        TableKey::PageUp => Some(cursor.map_or(0, |c| c.saturating_sub(page))),
        TableKey::PageDown => Some(cursor.map_or(0, |c| (c + page).min(last))),
        TableKey::Home => Some(0),
        TableKey::End => Some(last),
        _ => None,
    };
    if let Some(row) = target {
        let selection = match grid.mode {
            SelectionMode::None => selection.clone(),
            SelectionMode::Single => Selection::only(row),
            SelectionMode::Multi if extend => {
                let base = if selection.anchor.is_none() {
                    Selection {
                        anchor: cursor,
                        ..selection.clone()
                    }
                } else {
                    selection.clone()
                };
                base.ranged(row)
            }
            SelectionMode::Multi => selection.clone(),
        };
        return Step {
            cursor: Some(row),
            selection,
            activate: None,
        };
    }
    match key {
        TableKey::SelectAll if grid.mode == SelectionMode::Multi => Step {
            selection: Selection::all(grid.count),
            ..keep(cursor)
        },
        TableKey::Toggle => match (cursor, grid.mode) {
            (Some(row), SelectionMode::Multi) => Step {
                selection: selection.toggled(row),
                ..keep(cursor)
            },
            (Some(row), SelectionMode::Single) => Step {
                selection: Selection::only(row),
                ..keep(cursor)
            },
            _ => keep(cursor),
        },
        TableKey::Activate => Step {
            activate: cursor,
            ..keep(cursor)
        },
        _ => keep(cursor),
    }
}

/// The modifiers of a click.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ClickKeys {
    /// Shift: extend from the anchor.
    pub shift: bool,
    /// Ctrl or Command: toggle the row.
    pub secondary: bool,
}

/// The selection after a click on `row`.
pub(crate) fn click(
    row: usize,
    keys: ClickKeys,
    selection: &Selection,
    mode: SelectionMode,
) -> Selection {
    match mode {
        SelectionMode::None => selection.clone(),
        SelectionMode::Single => Selection::only(row),
        SelectionMode::Multi if keys.shift => selection.ranged(row),
        SelectionMode::Multi if keys.secondary => selection.toggled(row),
        SelectionMode::Multi => Selection::only(row),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: Grid = Grid {
        count: 10,
        page: 4,
        mode: SelectionMode::Multi,
    };

    fn rows(selection: &Selection) -> Vec<usize> {
        selection.rows().collect()
    }

    #[test]
    fn arrows_clamp_and_start_from_the_ends() {
        let none = Selection::none();
        assert_eq!(step(TableKey::Down, false, None, &none, GRID).cursor, Some(0));
        assert_eq!(step(TableKey::Up, false, None, &none, GRID).cursor, Some(9));
        assert_eq!(step(TableKey::Up, false, Some(0), &none, GRID).cursor, Some(0));
        assert_eq!(step(TableKey::Down, false, Some(9), &none, GRID).cursor, Some(9));
        assert_eq!(step(TableKey::PageDown, false, Some(8), &none, GRID).cursor, Some(9));
        assert_eq!(step(TableKey::PageUp, false, Some(5), &none, GRID).cursor, Some(1));
        assert_eq!(step(TableKey::Home, false, Some(5), &none, GRID).cursor, Some(0));
        assert_eq!(step(TableKey::End, false, Some(5), &none, GRID).cursor, Some(9));
    }

    #[test]
    fn shift_extends_from_the_row_the_cursor_started_on() {
        let none = Selection::none();
        let one = step(TableKey::Down, true, Some(2), &none, GRID);
        assert_eq!(rows(&one.selection), vec![2, 3]);
        let two = step(TableKey::Down, true, one.cursor, &one.selection, GRID);
        assert_eq!(rows(&two.selection), vec![2, 3, 4]);
        let back = step(TableKey::Up, true, two.cursor, &two.selection, GRID);
        assert_eq!(rows(&back.selection), vec![2, 3]);
    }

    #[test]
    fn single_mode_follows_the_cursor_and_ignores_select_all() {
        let grid = Grid {
            mode: SelectionMode::Single,
            ..GRID
        };
        let moved = step(TableKey::Down, false, Some(1), &Selection::only(1), grid);
        assert_eq!(rows(&moved.selection), vec![2]);
        let all = step(TableKey::SelectAll, false, Some(1), &moved.selection, grid);
        assert_eq!(rows(&all.selection), vec![2]);
    }

    #[test]
    fn space_toggles_select_all_selects_enter_activates() {
        let none = Selection::none();
        let on = step(TableKey::Toggle, false, Some(3), &none, GRID);
        assert_eq!(rows(&on.selection), vec![3]);
        let off = step(TableKey::Toggle, false, Some(3), &on.selection, GRID);
        assert!(off.selection.is_empty());
        assert_eq!(step(TableKey::SelectAll, false, None, &none, GRID).selection.len(), 10);
        assert_eq!(step(TableKey::Activate, false, Some(4), &none, GRID).activate, Some(4));
    }

    #[test]
    fn no_rows_means_no_cursor_and_none_mode_never_selects() {
        let empty = Grid { count: 0, ..GRID };
        assert_eq!(step(TableKey::Down, false, None, &Selection::none(), empty).cursor, None);
        let grid = Grid {
            mode: SelectionMode::None,
            ..GRID
        };
        let moved = step(TableKey::Down, false, Some(1), &Selection::none(), grid);
        assert!(moved.selection.is_empty());
    }

    #[test]
    fn clicks_follow_the_platform_conventions() {
        let base = Selection::only(2);
        let keys = |shift, secondary| ClickKeys { shift, secondary };
        let m = SelectionMode::Multi;
        assert_eq!(rows(&click(5, keys(false, false), &base, m)), vec![5]);
        assert_eq!(rows(&click(5, keys(false, true), &base, m)), vec![2, 5]);
        assert_eq!(rows(&click(4, keys(true, false), &base, m)), vec![2, 3, 4]);
        assert_eq!(rows(&click(5, keys(true, false), &base, SelectionMode::Single)), vec![5]);
    }

    #[test]
    fn key_names_map() {
        assert_eq!(TableKey::parse("a", Modifiers::default(), true), Some(TableKey::SelectAll));
        assert_eq!(TableKey::parse("a", Modifiers::default(), false), None);
        assert_eq!(TableKey::parse("space", Modifiers::default(), false), Some(TableKey::Toggle));
        assert_eq!(TableKey::parse("x", Modifiers::default(), false), None);
    }
}
