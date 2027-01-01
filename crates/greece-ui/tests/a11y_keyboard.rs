//! Keyboard tests: one per WAI-ARIA pattern (plan 10.7, 11.3).
//!
//! Each test draws a host, focuses a widget, sends real keystrokes and reads
//! what the widget reported back (a callback, the cursor, or the a11y tree).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, FocusHandle, IntoElement, ParentElement, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};
use greece_ui::blocks::Control as _;
use greece_ui::{
    A11yTree, Button, ColumnSpec, Draggable, Dropdown, Menu, MenuItem, Modal, Msg, Selection,
    SelectionMode, Slider, Tab, TabBar, Table, TableDelegate, TableState,
};

/// Draws one frame and lets pending work finish.
fn settle(visual: &mut VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    visual.run_until_parked();
}

/// The accessibility tree of the last frame.
fn tree(visual: &mut VisualTestContext) -> A11yTree {
    visual.simulate_accessibility_activation();
    settle(visual);
    let update = visual.update(|window, _| {
        window
            .last_a11y_tree_update()
            .cloned()
            .expect("tree after a draw")
    });
    A11yTree::new(update)
}

/// Moves focus to the next tab stop. A bare test window binds no Tab key
/// (the app shell does), so the test moves focus the way that binding would.
fn tab_in(visual: &mut VisualTestContext) {
    visual.update(|window, cx| window.focus_next(cx));
    settle(visual);
}

/// Sends `keys`, then draws so the next read sees the result.
fn press(visual: &mut VisualTestContext, keys: &str) {
    visual.simulate_keystrokes(keys);
    settle(visual);
}

fn focus(visual: &mut VisualTestContext, handle: &FocusHandle) {
    visual.update(|window, cx| window.focus(handle, cx));
    settle(visual);
}

// ---------------------------------------------------------------- Table

struct Rows;

impl TableDelegate for Rows {
    fn row_count(&self) -> usize {
        20
    }

    fn cell(&self, row: usize, column: usize, _: &mut Window, _: &mut App) -> AnyElement {
        div().child(format!("r{row}c{column}")).into_any_element()
    }
}

struct TableHost {
    state: TableState,
    selection: Rc<RefCell<Selection>>,
    activated: Rc<Cell<Option<usize>>>,
}

impl Render for TableHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let (selection, activated) = (self.selection.clone(), self.activated.clone());
        let current = self.selection.borrow().clone();
        div().size(px(500.0)).child(
            Table::new("t", &self.state, Msg::literal("Songs"), Rc::new(Rows))
                .column(ColumnSpec::new("a", Msg::literal("Title")).flex(1.0))
                .selection(&current, SelectionMode::Single)
                .on_select(move |next, _, _| *selection.borrow_mut() = next.clone())
                .on_activate(move |row, _, _| activated.set(Some(row))),
        )
    }
}

#[test]
fn table_arrows_home_end_move_the_cursor_and_enter_activates() {
    let mut cx = TestAppContext::single();
    let selection = Rc::new(RefCell::new(Selection::none()));
    let activated = Rc::new(Cell::new(None));
    let (view, mut visual) = cx.add_window_view({
        let (selection, activated) = (selection.clone(), activated.clone());
        move |_, cx| TableHost {
            state: TableState::new(cx),
            selection,
            activated,
        }
    });
    settle(&mut visual);
    let (handle, state) = visual.update(|_, cx| {
        let v = view.read(cx);
        (v.state.focus_handle().clone(), v.state.clone())
    });
    focus(&mut visual, &handle);

    press(&mut visual, "home");
    assert_eq!(state.cursor(), Some(0));
    press(&mut visual, "down down");
    assert_eq!(state.cursor(), Some(2));
    press(&mut visual, "up");
    assert_eq!(state.cursor(), Some(1));
    press(&mut visual, "end");
    assert_eq!(state.cursor(), Some(19));
    press(&mut visual, "home");
    assert_eq!(state.cursor(), Some(0));
    press(&mut visual, "down enter");
    assert_eq!(activated.get(), Some(1));
}

// ----------------------------------------------------------------- Tabs

struct TabsHost {
    changed: Rc<RefCell<Vec<usize>>>,
}

impl Render for TabsHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let changed = self.changed.clone();
        let selected = changed.borrow().last().copied().unwrap_or(0);
        div().w(px(500.0)).child(
            TabBar::new("tabs")
                .aria_label(Msg::literal("Sections"))
                .tab(Tab::new("one", Msg::literal("One")))
                .tab(Tab::new("two", Msg::literal("Two")))
                .tab(Tab::new("three", Msg::literal("Three")))
                .selected(selected)
                .on_change(move |ix, _, _| changed.borrow_mut().push(ix)),
        )
    }
}

#[test]
fn tabs_right_and_left_pick_the_neighbour_without_wrapping() {
    let mut cx = TestAppContext::single();
    let changed = Rc::new(RefCell::new(Vec::new()));
    let (_, mut visual) = cx.add_window_view({
        let changed = changed.clone();
        move |_, _| TabsHost { changed }
    });
    settle(&mut visual);
    tab_in(&mut visual);
    press(&mut visual, "right");
    assert_eq!(*changed.borrow(), vec![1]);
    press(&mut visual, "right");
    assert_eq!(*changed.borrow(), vec![1, 2]);
    press(&mut visual, "right");
    assert_eq!(*changed.borrow(), vec![1, 2], "no wrap past the last tab");
    press(&mut visual, "left");
    assert_eq!(*changed.borrow(), vec![1, 2, 1]);
}

/// Tabs followed by one more tab stop, to see where Tab goes.
struct TabsThenStop {
    changed: Rc<RefCell<Vec<usize>>>,
    after: FocusHandle,
}

impl Render for TabsThenStop {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::InteractiveElement as _;
        let changed = self.changed.clone();
        let selected = changed.borrow().last().copied().unwrap_or(0);
        div()
            .w(px(500.0))
            .child(
                TabBar::new("tabs")
                    .tab(Tab::new("one", Msg::literal("One")))
                    .tab(Tab::new("two", Msg::literal("Two")))
                    .tab(Tab::new("three", Msg::literal("Three")))
                    .selected(selected)
                    .on_change(move |ix, _, _| changed.borrow_mut().push(ix)),
            )
            .child(
                div()
                    .id("after")
                    .track_focus(&self.after)
                    .size(px(10.0)),
            )
    }
}

#[test]
fn tabs_are_one_tab_stop_and_home_end_move() {
    let mut cx = TestAppContext::single();
    let changed = Rc::new(RefCell::new(Vec::new()));
    let (host, mut visual) = cx.add_window_view({
        let changed = changed.clone();
        move |_, cx| TabsThenStop {
            changed,
            after: cx.focus_handle().tab_stop(true),
        }
    });
    settle(&mut visual);
    tab_in(&mut visual);
    tab_in(&mut visual);
    use gpui::AppContext as _;
    let after = visual.read_entity(&host, |h, _| h.after.clone());
    assert!(
        visual.update(|window, _| after.is_focused(window)),
        "one Tab leaves the strip"
    );
    press(&mut visual, "right");
    assert!(changed.borrow().is_empty(), "arrows do nothing outside the strip");
    // Back into the strip: the chosen tab is the stop.
    visual.update(|window, cx| window.focus_prev(cx));
    settle(&mut visual);
    press(&mut visual, "end");
    assert_eq!(*changed.borrow(), vec![2]);
    press(&mut visual, "home");
    assert_eq!(*changed.borrow(), vec![2, 0]);
}

// ----------------------------------------------------------------- Menu

struct MenuHost {
    picked: Rc<RefCell<Vec<&'static str>>>,
}

impl Render for MenuHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let item = |id: &'static str, label: &'static str| {
            let picked = self.picked.clone();
            MenuItem::new(id, Msg::literal(label))
                .on_select(move |_, _| picked.borrow_mut().push(id))
        };
        div().w(px(300.0)).child(
            Menu::new("menu")
                .aria_label(Msg::literal("Fruit"))
                .autofocus(true)
                .item(item("apple", "Apple"))
                .item(item("banana", "Banana"))
                .item(item("cherry", "Cherry")),
        )
    }
}

#[test]
fn menu_typeahead_jumps_to_the_matching_row() {
    let mut cx = TestAppContext::single();
    let picked = Rc::new(RefCell::new(Vec::new()));
    let (_, mut visual) = cx.add_window_view({
        let picked = picked.clone();
        move |_, _| MenuHost { picked }
    });
    settle(&mut visual);
    press(&mut visual, "c");
    press(&mut visual, "enter");
    assert_eq!(*picked.borrow(), vec!["cherry"]);
    press(&mut visual, "home");
    press(&mut visual, "down");
    press(&mut visual, "space");
    assert_eq!(*picked.borrow(), vec!["cherry", "banana"]);
}

// ------------------------------------------------------------- Dropdown

struct DropdownHost {
    chosen: Rc<Cell<Option<usize>>>,
    /// `Some`: the caller owns the trigger's focus handle.
    focus: Option<FocusHandle>,
}

impl Render for DropdownHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = self.chosen.clone();
        let mut dropdown = Dropdown::new("size", chosen.get())
            .label(Msg::literal("Size"))
            .option(Msg::literal("Small"))
            .option(Msg::literal("Medium"))
            .option(Msg::literal("Large"))
            .on_change(move |ix, _, _| chosen.set(Some(ix)));
        if let Some(focus) = &self.focus {
            dropdown = dropdown.focus_handle(focus);
        }
        div().w(px(300.0)).h(px(300.0)).child(dropdown)
    }
}

fn expanded(visual: &mut VisualTestContext) -> Option<bool> {
    tree(visual)
        .find_by_author_id("size")
        .expect("dropdown node")
        .is_expanded()
}

#[test]
fn dropdown_opens_with_down_and_closes_with_escape() {
    greece_ui::i18n::register_ftl("en-US", include_str!("../locales/en-US/select.ftl"))
        .expect("select.ftl parses");
    let mut cx = TestAppContext::single();
    let chosen = Rc::new(Cell::new(None));
    let (view, mut visual) = cx.add_window_view({
        let chosen = chosen.clone();
        move |_, cx| DropdownHost {
            chosen,
            focus: Some(cx.focus_handle().tab_stop(true)),
        }
    });
    settle(&mut visual);
    let handle = visual.update(|_, cx| view.read(cx).focus.clone().expect("handle"));
    focus(&mut visual, &handle);
    assert_eq!(expanded(&mut visual), Some(false));
    press(&mut visual, "down");
    assert_eq!(expanded(&mut visual), Some(true));
    press(&mut visual, "escape");
    assert_eq!(expanded(&mut visual), Some(false));
    assert_eq!(chosen.get(), None, "Escape must not pick a value");
    press(&mut visual, "down");
    press(&mut visual, "down enter");
    assert_eq!(chosen.get(), Some(0));
}

#[test]
fn dropdown_without_a_caller_handle_is_reachable_by_tab() {
    let mut cx = TestAppContext::single();
    let (_, mut visual) = cx.add_window_view(|_, _| DropdownHost {
        chosen: Rc::new(Cell::new(None)),
        focus: None,
    });
    settle(&mut visual);
    tab_in(&mut visual);
    press(&mut visual, "down");
    assert_eq!(expanded(&mut visual), Some(true));
}

#[test]
fn dropdown_reopen_gets_a_fresh_menu() {
    greece_ui::i18n::register_ftl("en-US", include_str!("../locales/en-US/select.ftl"))
        .expect("select.ftl parses");
    let mut cx = TestAppContext::single();
    let chosen = Rc::new(Cell::new(None));
    let (view, mut visual) = cx.add_window_view({
        let chosen = chosen.clone();
        move |_, cx| DropdownHost {
            chosen,
            focus: Some(cx.focus_handle().tab_stop(true)),
        }
    });
    settle(&mut visual);
    let handle = visual.update(|_, cx| view.read(cx).focus.clone().expect("handle"));
    focus(&mut visual, &handle);
    // First opening: the active row ends on the second option.
    press(&mut visual, "down");
    press(&mut visual, "down down enter");
    assert_eq!(chosen.get(), Some(1));
    // Reopened at once, without waiting out the close fade: the menu starts over
    // (no active row), so one Down lands on the first option, not the third.
    press(&mut visual, "down");
    assert_eq!(expanded(&mut visual), Some(true));
    press(&mut visual, "down enter");
    assert_eq!(chosen.get(), Some(0));
}

#[test]
fn dropdown_opened_by_prop_and_by_default_render_alike() {
    use greece_ui::blocks::Overlay as _;
    let render = |controlled: bool| {
        let mut cx = TestAppContext::single();
        let (_, mut visual) = cx.add_window_view(move |_, _| OpenHost { controlled });
        settle(&mut visual);
        let t = tree(&mut visual);
        assert_eq!(t.find_by_author_id("size").expect("node").is_expanded(), Some(true));
        t.summary()
    };

    struct OpenHost {
        controlled: bool,
    }
    impl Render for OpenHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let dropdown = Dropdown::new("size", Some(0))
                .label(Msg::literal("Size"))
                .option(Msg::literal("Small"))
                .option(Msg::literal("Large"));
            let dropdown = if self.controlled {
                dropdown.open(true)
            } else {
                dropdown.default_open(true)
            };
            div().w(px(300.0)).h(px(300.0)).child(dropdown)
        }
    }
    assert_eq!(render(true), render(false));
}

// --------------------------------------------------------------- Slider

struct SliderHost {
    value: Rc<Cell<f32>>,
}

impl Render for SliderHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let value = self.value.clone();
        div().w(px(300.0)).child(
            Slider::new("vol", value.get())
                .label(Msg::literal("Volume"))
                .range(0.0, 100.0)
                .step(5.0)
                .page_step(20.0)
                .on_change(move |v, _, _| value.set(v)),
        )
    }
}

fn slider_view(cx: &mut TestAppContext, value: &Rc<Cell<f32>>) -> VisualTestContext {
    let value = value.clone();
    let (_, mut visual) = cx.add_window_view(move |_, _| SliderHost { value });
    settle(&mut visual);
    visual
}

#[test]
fn slider_arrows_home_end_and_page_keys_change_the_value() {
    let mut cx = TestAppContext::single();
    let value = Rc::new(Cell::new(40.0));
    let mut visual = slider_view(&mut cx, &value);
    // Tab cannot reach the handle (see the ignored test below), so a press on
    // the handle itself focuses it; a press on the handle does not move it.
    let t = tree(&mut visual);
    let b = t
        .find_by_author_id("vol")
        .and_then(|n| n.bounds())
        .unwrap_or_else(|| panic!("slider bounds:\n{}", t.summary()));
    // AccessKit bounds are in device pixels.
    let scale = f64::from(visual.update(|window, _| window.scale_factor()));
    let center = gpui::point(
        px(((b.x0 + b.x1) / 2.0 / scale) as f32),
        px(((b.y0 + b.y1) / 2.0 / scale) as f32),
    );
    visual.simulate_click(center, gpui::Modifiers::default());
    settle(&mut visual);
    assert_eq!(value.get(), 40.0, "a press on the handle keeps the value");
    let t = tree(&mut visual);
    assert_eq!(
        t.focused_node().and_then(|n| n.author_id()),
        Some("vol"),
        "bounds {b:?}\n{}",
        t.summary()
    );

    press(&mut visual, "right");
    assert_eq!(value.get(), 45.0);
    press(&mut visual, "left");
    press(&mut visual, "left");
    assert_eq!(value.get(), 35.0);
    press(&mut visual, "pageup");
    assert_eq!(value.get(), 55.0);
    press(&mut visual, "home");
    assert_eq!(value.get(), 0.0);
    press(&mut visual, "end");
    assert_eq!(value.get(), 100.0);
}

#[test]
fn slider_is_reachable_by_tab() {
    let mut cx = TestAppContext::single();
    let value = Rc::new(Cell::new(40.0));
    let mut visual = slider_view(&mut cx, &value);
    tab_in(&mut visual);
    press(&mut visual, "right");
    assert_eq!(value.get(), 45.0);
}

// ------------------------------------------------------------ Draggable

struct DragHost {
    nudges: Rc<RefCell<Vec<i32>>>,
}

impl Render for DragHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let nudges = self.nudges.clone();
        div().w(px(300.0)).child(
            Draggable::new("row", 7_u32)
                .label(Msg::literal("Track 7"))
                .grip(true)
                .child("Track 7")
                .on_nudge(move |by, _, _| nudges.borrow_mut().push(by)),
        )
    }
}

#[test]
fn draggable_alt_arrows_nudge_and_plain_arrows_do_not() {
    let mut cx = TestAppContext::single();
    let nudges = Rc::new(RefCell::new(Vec::new()));
    let (_, mut visual) = cx.add_window_view({
        let nudges = nudges.clone();
        move |_, _| DragHost { nudges }
    });
    settle(&mut visual);
    tab_in(&mut visual);
    press(&mut visual, "alt-down");
    press(&mut visual, "alt-up");
    press(&mut visual, "down");
    assert_eq!(*nudges.borrow(), vec![1, -1]);
}

// ---------------------------------------------------------------- Modal

struct ModalHost {
    first: FocusHandle,
    second: FocusHandle,
    dismissed: Rc<Cell<u32>>,
}

impl Render for ModalHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let dismissed = self.dismissed.clone();
        div().relative().w(px(600.0)).h(px(400.0)).child(
            Modal::new("m", Msg::literal("Discard changes?"))
                .tab_stop(self.first.clone())
                .tab_stop(self.second.clone())
                .initial_focus(&self.first)
                .on_dismiss(move |_, _| dismissed.set(dismissed.get() + 1))
                .child("Your edits will be lost.")
                .action(Button::new("keep", "Keep").focus_handle(&self.first))
                .action(Button::new("drop", "Discard").focus_handle(&self.second)),
        )
    }
}

#[test]
fn modal_traps_tab_focus_and_escape_dismisses() {
    let mut cx = TestAppContext::single();
    let dismissed = Rc::new(Cell::new(0));
    let (view, mut visual) = cx.add_window_view({
        let dismissed = dismissed.clone();
        move |_, cx| ModalHost {
            first: cx.focus_handle().tab_stop(true),
            second: cx.focus_handle().tab_stop(true),
            dismissed,
        }
    });
    settle(&mut visual);
    let (first, second) = visual.update(|_, cx| {
        let v = view.read(cx);
        (v.first.clone(), v.second.clone())
    });
    let focused = |visual: &mut VisualTestContext| visual.update(|w, cx| w.focused(cx));

    assert_eq!(focused(&mut visual), Some(first.clone()), "initial focus");
    tab_in(&mut visual);
    assert_eq!(focused(&mut visual), Some(second.clone()));
    tab_in(&mut visual);
    assert_eq!(
        focused(&mut visual),
        Some(first.clone()),
        "Tab wraps inside the dialog"
    );
    press(&mut visual, "shift-tab");
    assert_eq!(
        focused(&mut visual),
        Some(second),
        "Shift-Tab wraps backwards"
    );

    press(&mut visual, "escape");
    assert_eq!(dismissed.get(), 1);
}
