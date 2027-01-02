//! Demos of the Data group (owner: agent 16).
//!
//! The table demo shows: a live multi-select table over 5,000 rows with
//! sorting, a readout of the sort and selection the caller holds, long and
//! short cells, a narrow probe where the table scrolls sideways, a
//! single-select table, and an empty table. The table is not translucent, so
//! there is no surface stage.

use crate::state::keyed_state;
use std::rc::Rc;

use greece::gpui::{
    AnyElement, App, Entity, IntoElement, ParentElement, SharedString, Styled, Window, div, px,
};
use greece::{
    Align, ColumnSpec, Msg, Room, Selection, SelectionMode, SortDirection, SortState, Table,
    TableDelegate, TableState,
};

use crate::catalog::{Entry, Group, Status};
use crate::frame::{DemoFrame, Note, WidthProbe};

/// Rows in the live table.
const ROWS: usize = 5_000;
/// Height of each table stage, in design pixels. Local to the demo.
const STAGE_HEIGHT: f32 = 260.0;

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![Entry {
        name: "Table",
        group: Group::Data,
        status: Status::Done,
        agent: 16,
        demo: table,
    }]
}

/// Song rows made from the row number: every seventh title is very long, and
/// `order` maps a displayed row to its number, so sorting is visible.
struct Songs {
    order: Vec<usize>,
}

impl Songs {
    fn new(count: usize, sort: Option<SortState>) -> Self {
        let mut order: Vec<usize> = (0..count).collect();
        if let Some(sort) = sort {
            let key = |n: &usize| match sort.column {
                0 => title(*n).to_string(),
                _ => format!("{:08}", seconds(*n)),
            };
            order.sort_by_key(key);
            if sort.direction == SortDirection::Descending {
                order.reverse();
            }
        }
        Self { order }
    }
}

fn title(n: usize) -> SharedString {
    if n % 7 == 6 {
        Msg::key("gallery-data-long-title")
            .arg("n", n as i64)
            .resolve()
    } else {
        format!("Song {n}").into()
    }
}

fn seconds(n: usize) -> usize {
    60 + (n * 37) % 400
}

impl TableDelegate for Songs {
    fn row_count(&self) -> usize {
        self.order.len()
    }

    fn cell(&self, row: usize, column: usize, _: &mut Window, _: &mut App) -> AnyElement {
        let n = self.order[row];
        let text: SharedString = match column {
            0 => title(n),
            _ => format!("{}:{:02}", seconds(n) / 60, seconds(n) % 60).into(),
        };
        div().truncate().child(text).into_any_element()
    }

    fn row_id(&self, row: usize) -> SharedString {
        self.order[row].to_string().into()
    }

    fn row_label(&self, row: usize) -> Option<SharedString> {
        Some(title(self.order[row]))
    }
}

/// A value the demo keeps across frames.
fn held<T: Clone + 'static>(
    window: &mut Window,
    cx: &mut App,
    key: &'static str,
    start: T,
) -> (Entity<T>, T) {
    let state = keyed_state(window, key, cx, move |_, _| start);
    let value = state.read(cx).clone();
    (state, value)
}

fn set<T: 'static>(entity: &Entity<T>, cx: &mut App, value: T) {
    entity.update(cx, |v, cx| {
        *v = value;
        cx.notify();
    });
}

fn columns(table: Table) -> Table {
    table
        .column(
            ColumnSpec::new("title", "gallery-data-col-title")
                .width(200.0)
                .flex(1.0)
                .sortable(true),
        )
        .column(
            ColumnSpec::new("time", "gallery-data-col-time")
                .width(80.0)
                .align(Align::End)
                .sortable(true),
        )
}

fn table(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = keyed_state(window, "demo-table-state", cx, |_, cx| TableState::new(cx))
        .read(cx)
        .clone();
    let narrow = keyed_state(window, "demo-table-narrow", cx, |_, cx| TableState::new(cx))
        .read(cx)
        .clone();
    let single = keyed_state(window, "demo-table-single", cx, |_, cx| TableState::new(cx))
        .read(cx)
        .clone();
    let empty = keyed_state(window, "demo-table-empty", cx, |_, cx| TableState::new(cx))
        .read(cx)
        .clone();
    let (sort_live, sort) = held(window, cx, "demo-table-sort", None::<SortState>);
    let (pick_live, picked) = held(window, cx, "demo-table-pick", Selection::none());
    let (one_live, one) = held(window, cx, "demo-table-one", Selection::only(1));
    let (act_live, activated) = held(window, cx, "demo-table-activated", None::<usize>);

    let readout = Msg::key("gallery-data-readout")
        .arg("selected", picked.len() as i64)
        .arg(
            "sort",
            match sort {
                None => "-".to_string(),
                Some(s) => format!("{} {:?}", s.column, s.direction),
            },
        )
        .arg(
            "activated",
            activated.map_or("-".to_string(), |row| row.to_string()),
        );

    let live = columns(Table::new(
        "demo-table",
        &state,
        "gallery-data-label",
        Rc::new(Songs::new(ROWS, sort)),
    ))
    .sort(sort)
    .selection(&picked, SelectionMode::Multi)
    .on_sort({
        let sort_live = sort_live.clone();
        let pick_live = pick_live.clone();
        move |next, _, cx| {
            set(&sort_live, cx, Some(next));
            // Rows are selected by index, so a new order clears the selection.
            set(&pick_live, cx, Selection::none());
        }
    })
    .on_select(move |next, _, cx| set(&pick_live, cx, next.clone()))
    .on_activate(move |row, _, cx| set(&act_live, cx, Some(row)));

    let narrow_table = columns(Table::new(
        "demo-table-narrow-view",
        &narrow,
        "gallery-data-label",
        Rc::new(Songs::new(40, None)),
    ));
    let single_table = columns(Table::new(
        "demo-table-single-view",
        &single,
        "gallery-data-label",
        Rc::new(Songs::new(40, None)),
    ))
    .selection(&one, SelectionMode::Single)
    .on_select(move |next, _, cx| set(&one_live, cx, next.clone()));
    let empty_table = columns(Table::new(
        "demo-table-empty-view",
        &empty,
        "gallery-data-label",
        Rc::new(Songs::new(0, None)),
    ));

    let stage = |element: Table| div().h(px(STAGE_HEIGHT)).child(element);
    DemoFrame::new("Table", Status::Done)
        .child(Note::new("gallery-data-note"))
        .child(Note::new(readout))
        .child(stage(live))
        .child(Note::new("gallery-data-single-note"))
        .child(stage(single_table))
        .child(Note::new("gallery-data-narrow-note"))
        .child(WidthProbe::new(Room::Narrow).child(stage(narrow_table)))
        .child(Note::new("gallery-data-empty-note"))
        .child(div().h(px(STAGE_HEIGHT / 2.0)).child(empty_table))
        .into_any_element()
}
