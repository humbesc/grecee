//! Accessibility tests for the data group.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext,
    Window, div, px,
};
use greece_ui::{
    Align, ColumnSpec, Msg, Selection, SelectionMode, SortDirection, SortState, Table,
    TableDelegate, TableState, a11y_lint, a11y_tree,
};

const ROWS: usize = 10_000;

/// A fake delegate: a seam test double for the table.
struct Fake(usize);

impl TableDelegate for Fake {
    fn row_count(&self) -> usize {
        self.0
    }

    fn cell(&self, row: usize, column: usize, _: &mut Window, _: &mut App) -> AnyElement {
        div().child(format!("r{row}c{column}")).into_any_element()
    }

    fn row_label(&self, row: usize) -> Option<gpui::SharedString> {
        Some(format!("Row {row}").into())
    }
}

/// A delegate whose display order is a permutation of the data, as after a sort.
/// `stable` chooses whether it overrides `row_id` to follow the data.
struct Sorted {
    order: Vec<usize>,
    stable: bool,
}

impl TableDelegate for Sorted {
    fn row_count(&self) -> usize {
        self.order.len()
    }

    fn cell(&self, row: usize, _: usize, _: &mut Window, _: &mut App) -> AnyElement {
        div().child(format!("d{}", self.order[row])).into_any_element()
    }

    fn row_id(&self, row: usize) -> gpui::SharedString {
        if self.stable {
            format!("data-{}", self.order[row]).into()
        } else {
            row.to_string().into()
        }
    }

    fn row_label(&self, row: usize) -> Option<gpui::SharedString> {
        Some(format!("Data {}", self.order[row]).into())
    }
}

struct SortedHost {
    state: TableState,
    delegate: Rc<Sorted>,
}

impl Render for SortedHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size(px(500.0)).child(
            Table::new("sorted", &self.state, Msg::literal("Sorted"), self.delegate.clone())
                .column(ColumnSpec::new("a", Msg::literal("Title")).flex(1.0)),
        )
    }
}

/// The node id of the row labelled "Data 1", when the rows are shown in `order`.
fn data_row_node(order: Vec<usize>, stable: bool) -> gpui::accesskit::NodeId {
    greece_ui::i18n::register_ftl("en-US", include_str!("../locales/en-US/data.ftl"))
        .expect("data.ftl parses");
    let delegate = Rc::new(Sorted { order, stable });
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, cx| SortedHost {
        state: TableState::new(cx),
        delegate,
    });
    let tree = a11y_tree(window, &mut cx);
    assert_eq!(a11y_lint(&tree), Vec::<String>::new());
    tree.nodes()
        .find(|(_, n)| n.role() == Role::Row && n.label() == Some("Data 1"))
        .map(|(id, _)| id)
        .unwrap_or_else(|| panic!("no Data 1 row in:\n{}", tree.summary()))
}

#[test]
fn row_id_override_keeps_row_identity_when_the_order_changes() {
    let (a, b) = (vec![0, 1, 2], vec![2, 0, 1]);
    assert_eq!(data_row_node(a.clone(), true), data_row_node(b.clone(), true));
    // The default (row index) loses identity under sorting.
    assert_ne!(data_row_node(a, false), data_row_node(b, false));
}

struct Host {
    state: TableState,
    rows: usize,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size(px(500.0)).child(
            Table::new(
                "songs",
                &self.state,
                Msg::literal("Songs"),
                Rc::new(Fake(self.rows)),
            )
            .column(ColumnSpec::new("a", Msg::literal("Title")).flex(1.0).sortable(true))
            .column(ColumnSpec::new("b", Msg::literal("Time")).align(Align::End))
            .sort(Some(SortState {
                column: 0,
                direction: SortDirection::Ascending,
            }))
            .selection(&Selection::only(1), SelectionMode::Multi)
            .on_sort(|_, _, _| {}),
        )
    }
}

fn tree(rows: usize) -> greece_ui::A11yTree {
    greece_ui::i18n::register_ftl("en-US", include_str!("../locales/en-US/data.ftl"))
        .expect("data.ftl parses");
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, cx| Host {
        state: TableState::new(cx),
        rows,
    });
    a11y_tree(window, &mut cx)
}

#[test]
fn table_has_headers_rows_and_cells_and_builds_only_nearby_rows() {
    let tree = tree(ROWS);
    let table = tree
        .find_by_role_and_label(Role::Table, "Songs")
        .unwrap_or_else(|| panic!("no table in:\n{}", tree.summary()));
    assert_eq!(table.row_count(), Some(ROWS + 1));
    assert_eq!(table.column_count(), Some(2));
    assert!(tree.contains_role_and_label(Role::ColumnHeader, "Title"));
    assert!(tree.contains_role_and_label(Role::ColumnHeader, "Time"));

    let rows = tree
        .nodes()
        .filter(|(_, n)| n.role() == Role::Row)
        .count();
    assert!(rows > 1 && rows < ROWS / 10, "built {rows} rows");
    let cells = tree.nodes().filter(|(_, n)| n.role() == Role::Cell).count();
    assert_eq!(cells, (rows - 1) * 2);
}

#[test]
fn selected_row_is_announced_and_the_tree_passes_the_lint() {
    let tree = tree(50);
    let row = tree
        .find_by_role_and_label(Role::Row, "Row 1")
        .unwrap_or_else(|| panic!("no row in:\n{}", tree.summary()));
    assert_eq!(row.is_selected(), Some(true));
    let other = tree.find_by_role_and_label(Role::Row, "Row 2").unwrap();
    assert_eq!(other.is_selected(), Some(false));
    assert_eq!(a11y_lint(&tree), Vec::<String>::new());
}

#[test]
fn empty_table_shows_its_message() {
    let tree = tree(0);
    assert!(tree.find_by_role(Role::Table).is_some());
    assert!(tree.nodes().all(|(_, n)| n.role() != Role::Cell));
}
