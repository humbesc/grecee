//! Accessibility coverage for public types the group tests did not reach:
//! `Popovers`, `Grip`, `ClippedText` and the toast stack (plan 11.3).
//!
//! There is no public toast host or stack type: `ToastCard` is the only toast
//! API, and a caller stacks cards in its own column. The toast test therefore
//! covers a stack of cards (live-region roles, order, keyboard dismiss).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement, Render, Role, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};
use greece_ui::{
    A11yTree, Button, ClippedText, Draggable, FeedbackKind, Grip, Msg, Placement, Popover,
    Popovers, ToastCard, a11y_lint,
};

fn settle(visual: &mut VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    visual.run_until_parked();
}

/// Moves focus to the next tab stop. A bare test window binds no Tab key
/// (the app shell does), so the test moves focus the way that binding would.
fn tab_in(visual: &mut VisualTestContext) {
    visual.update(|window, cx| window.focus_next(cx));
    settle(visual);
}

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

// ------------------------------------------------------------- Popovers

struct PopoverHost {
    group: Popovers,
}

impl PopoverHost {
    fn popover(&self, id: &'static str, label: &'static str) -> Popover {
        Popover::new(id)
            .group(&self.group)
            .placement(Placement::BottomStart)
            .aria_label(Msg::literal(label))
            .trigger(Button::new(format!("{id}-trigger"), label))
            .content(format!("{label} body"))
    }
}

impl Render for PopoverHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .w(px(600.0))
            .h(px(400.0))
            .child(self.popover("pa", "Alpha"))
            .child(self.popover("pb", "Beta"))
    }
}

#[test]
fn popovers_show_one_surface_and_escape_closes_it() {
    let mut cx = TestAppContext::single();
    let group = Popovers::new();
    let (_, mut visual) = cx.add_window_view({
        let group = group.clone();
        move |_, _| PopoverHost { group }
    });
    let dialogs = |t: &A11yTree| {
        t.nodes()
            .filter(|(_, n)| n.role() == Role::Dialog)
            .map(|(_, n)| n.label().unwrap_or_default().to_string())
            .collect::<Vec<_>>()
    };
    assert!(
        dialogs(&tree(&mut visual)).is_empty(),
        "closed at the start"
    );

    visual.update(|window, _| group.open("pa", window));
    let t = tree(&mut visual);
    assert!(
        t.contains_role_and_label(Role::Dialog, "Alpha"),
        "{}",
        t.summary()
    );

    // Opening another closes the first: the group keeps one open.
    visual.update(|window, _| group.open("pb", window));
    assert!(!group.is_open(&"pa".into()) && group.is_open(&"pb".into()));
    std::thread::sleep(Duration::from_millis(600));
    settle(&mut visual);
    let t = tree(&mut visual);
    assert_eq!(dialogs(&t), vec!["Beta".to_string()], "{}", t.summary());

    // Focus moved into the surface on open, so Escape reaches it.
    visual.simulate_keystrokes("escape");
    assert_eq!(group.current(), None);
    std::thread::sleep(Duration::from_millis(600));
    settle(&mut visual);
    assert!(dialogs(&tree(&mut visual)).is_empty());
}

// ----------------------------------------------------------------- Grip

struct GripHost;

impl Render for GripHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(
                Draggable::new("with", 1_u32)
                    .label(Msg::literal("Track 1"))
                    .grip(true)
                    .child("Track 1"),
            )
            .child(
                Draggable::new("without", 2_u32)
                    .label(Msg::literal("Track 2"))
                    .child("Track 2"),
            )
            .child(div().id("bare").child(Grip))
    }
}

#[test]
fn grip_is_decorative_and_does_not_change_the_draggable_node() {
    let mut cx = TestAppContext::single();
    let (_, mut visual) = cx.add_window_view(|_, _| GripHost);
    let t = tree(&mut visual);
    for id in ["with", "without"] {
        let node = t.find_by_author_id(id).expect(id);
        assert_eq!(node.role(), Role::Group, "{id}");
    }
    assert_eq!(
        t.find_by_author_id("with").and_then(|n| n.label()),
        Some("Track 1")
    );
    // The handle adds no control of its own: the group is the one named node.
    assert!(
        t.nodes().all(|(_, n)| n.role() != Role::Button),
        "{}",
        t.summary()
    );
    assert!(a11y_lint(&t).is_empty(), "{:?}", a11y_lint(&t));
}

// ---------------------------------------------------------- ClippedText

struct ClipHost;

const LONG: &str = "A very long song title that cannot possibly fit in a narrow column";

impl Render for ClipHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(ClippedText::new("clipped", Msg::literal(LONG)).max_width(px(60.0)))
            .child(ClippedText::new("fits", Msg::literal("Short")).max_width(px(600.0)))
    }
}

#[test]
fn clipped_text_exposes_the_full_text_to_assistive_technology() {
    let mut cx = TestAppContext::single();
    let (_, mut visual) = cx.add_window_view(|_, _| ClipHost);
    let t = tree(&mut visual);
    let exposes = |text: &str| {
        t.nodes().any(|(_, n)| {
            n.label() == Some(text) || n.value() == Some(text) || n.description() == Some(text)
        })
    };
    assert!(
        exposes(LONG),
        "clipped text must keep its full text:\n{}",
        t.summary()
    );
    assert!(
        t.find_by_author_id("fits-tooltip").is_none(),
        "text that fits needs no tooltip:\n{}",
        t.summary()
    );
    assert!(a11y_lint(&t).is_empty(), "{:?}", a11y_lint(&t));
}

// ----------------------------------------------------------- Toast stack

struct ToastHost {
    dismissed: Rc<Cell<u32>>,
}

impl Render for ToastHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let dismissed = self.dismissed.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .w(px(400.0))
            .child(
                ToastCard::new("t1", Msg::literal("Saved"))
                    .kind(FeedbackKind::Success)
                    .on_dismiss(move |_, _, _| dismissed.set(dismissed.get() + 1)),
            )
            .child(ToastCard::new("t2", Msg::literal("Disk full")).kind(FeedbackKind::Error))
            .child(ToastCard::new("t3", Msg::literal("Syncing")).kind(FeedbackKind::Info))
    }
}

#[test]
fn toast_stack_announces_each_card_and_dismisses_from_the_keyboard() {
    greece_ui::i18n::register_ftl("en-US", include_str!("../locales/en-US/feedback.ftl"))
        .expect("feedback.ftl parses");
    let mut cx = TestAppContext::single();
    let dismissed = Rc::new(Cell::new(0));
    let (_, mut visual) = cx.add_window_view({
        let dismissed = dismissed.clone();
        move |_, _| ToastHost { dismissed }
    });
    let t = tree(&mut visual);
    for (role, label) in [
        (Role::Status, "Success: Saved"),
        (Role::Alert, "Error: Disk full"),
        (Role::Status, "Information: Syncing"),
        (Role::Button, "Dismiss"),
    ] {
        assert!(
            t.contains_role_and_label(role, label),
            "{role:?} {label:?}\n{}",
            t.summary()
        );
    }
    // Errors interrupt; the rest wait their turn.
    let alerts = t.nodes().filter(|(_, n)| n.role() == Role::Alert).count();
    assert_eq!(alerts, 1);
    assert!(a11y_lint(&t).is_empty(), "{:?}", a11y_lint(&t));

    tab_in(&mut visual);
    let t = tree(&mut visual);
    assert_eq!(
        t.focused_node().and_then(|n| n.label()),
        Some("Dismiss"),
        "{}",
        t.summary()
    );
    visual.simulate_keystrokes("enter");
    assert_eq!(dismissed.get(), 1, "Enter on the focused Dismiss button");
}
