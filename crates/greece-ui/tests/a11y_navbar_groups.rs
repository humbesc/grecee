//! Keyboard and accessibility tests for collapsible NavBar groups.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window,
    div, px,
};
use greece_ui::{A11yTree, Msg, NavBar, NavBarItem};

struct Host {
    events: Rc<RefCell<Vec<(usize, bool)>>>,
    folded: Vec<usize>,
    collapsible: bool,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let events = self.events.clone();
        let items = vec![
            NavBarItem::without_icon(0, Msg::literal("Home")).group(Msg::literal("Main")),
            NavBarItem::without_icon(1, Msg::literal("Songs")).group(Msg::literal("Library")),
        ];
        div().h(px(300.0)).w(px(220.0)).child(
            NavBar::new(items)
                .collapsible_groups(self.collapsible)
                .folded_groups(self.folded.clone())
                .on_group_toggle(move |index, expanded, _, _| {
                    events.borrow_mut().push((index, expanded));
                }),
        )
    }
}

fn settle(visual: &mut VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    visual.run_until_parked();
}

fn tree(visual: &mut VisualTestContext) -> A11yTree {
    visual.simulate_accessibility_activation();
    settle(visual);
    let update = visual.update(|window, _| window.last_a11y_tree_update().cloned().expect("tree"));
    A11yTree::new(update)
}

type Events = Rc<RefCell<Vec<(usize, bool)>>>;

fn setup(
    cx: &mut TestAppContext,
    collapsible: bool,
    folded: Vec<usize>,
) -> (Events, VisualTestContext) {
    let events = Events::default();
    let (_, mut visual) = cx.add_window_view({
        let events = events.clone();
        move |_, _| Host {
            events,
            folded,
            collapsible,
        }
    });
    settle(&mut visual);
    (events, visual)
}

/// Tab past the scroll area onto the first heading.
fn focus_heading(visual: &mut VisualTestContext) {
    for _ in 0..2 {
        visual.update(|window, cx| window.focus_next(cx));
        settle(visual);
    }
}

#[test]
fn headings_are_not_buttons_by_default() {
    let mut cx = TestAppContext::single();
    let (_, mut visual) = setup(&mut cx, false, vec![]);
    assert!(
        tree(&mut visual)
            .find_by_author_id("greece-nav-group-0")
            .is_none()
    );
}

#[test]
fn heading_reports_expanded_and_toggles_with_enter_and_space() {
    let mut cx = TestAppContext::single();
    let (events, mut visual) = setup(&mut cx, true, vec![]);
    let heading = tree(&mut visual);
    let node = heading
        .find_by_author_id("greece-nav-group-0")
        .expect("heading");
    assert_eq!(node.is_expanded(), Some(true));
    assert!(heading.contains_role_and_label(gpui::Role::Button, "Home"));
    focus_heading(&mut visual);
    visual.simulate_keystrokes("enter");
    visual.simulate_keystrokes("space");
    settle(&mut visual);
    assert_eq!(*events.borrow(), vec![(0, false), (0, false)]);
}

#[test]
fn folded_group_hides_its_items_and_reports_collapsed() {
    let mut cx = TestAppContext::single();
    let (events, mut visual) = setup(&mut cx, true, vec![0]);
    let t = tree(&mut visual);
    assert_eq!(
        t.find_by_author_id("greece-nav-group-0")
            .unwrap()
            .is_expanded(),
        Some(false)
    );
    assert!(t.find_by_author_id("greece-nav-item-0").is_none());
    assert!(t.find_by_author_id("greece-nav-item-1").is_some());
    focus_heading(&mut visual);
    visual.simulate_keystrokes("enter");
    assert_eq!(
        *events.borrow(),
        vec![(0, true)],
        "unfolding reports expanded"
    );
}

#[test]
fn bar_is_one_tab_stop_and_arrows_home_end_move() {
    let mut cx = TestAppContext::single();
    let (events, mut visual) = setup(&mut cx, true, vec![]);
    // Scroll area, then the first entry (heading 0).
    focus_heading(&mut visual);
    // Down moves to the item below the heading; Up returns; neither toggles.
    visual.simulate_keystrokes("down");
    visual.simulate_keystrokes("up");
    visual.simulate_keystrokes("enter");
    settle(&mut visual);
    assert_eq!(*events.borrow(), vec![(0, false)], "Up and Down stay in the bar");
    // End reaches the last entry, Home the first; Enter on the first is the heading toggle.
    visual.simulate_keystrokes("end");
    visual.simulate_keystrokes("home");
    visual.simulate_keystrokes("enter");
    settle(&mut visual);
    assert_eq!(events.borrow().len(), 2, "Home returns to the first heading");
}
