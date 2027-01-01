//! Accessibility tests for the toggles group.

use gpui::accesskit::Toggled;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Mutex;

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, Role,
    StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, Window, div,
};
use greece_ui::blocks::Control as _;
use greece_ui::{Checkbox, Msg, Radio, RadioGroup, Switch, a11y_lint, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(Checkbox::new("cb-on", true).label(Msg::literal("Checked")))
            .child(Checkbox::new("cb-off", false).label(Msg::literal("Unchecked")))
            .child(
                Checkbox::new("cb-mixed", false)
                    .indeterminate(true)
                    .label(Msg::literal("Some")),
            )
            .child(
                Checkbox::new("cb-disabled", false)
                    .disabled(true)
                    .label(Msg::literal("Locked")),
            )
            .child(Switch::new("sw", true).label(Msg::literal("Wi-Fi")))
            .child(Radio::new("solo", true).label(Msg::literal("Solo")))
            .child(
                RadioGroup::new("size", Some(1))
                    .label(Msg::literal("Size"))
                    .option(Msg::literal("Small"))
                    .option(Msg::literal("Medium"))
                    .disabled_option(Msg::literal("Large")),
            )
    }
}

#[test]
fn toggles_are_announced_with_state() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);
    let state = |id: &str| tree.find_by_author_id(id).and_then(|n| n.toggled());

    for (role, label) in [
        (Role::CheckBox, "Checked"),
        (Role::Switch, "Wi-Fi"),
        (Role::RadioButton, "Solo"),
        (Role::RadioButton, "Medium"),
        (Role::RadioGroup, "Size"),
    ] {
        assert!(
            tree.contains_role_and_label(role, label),
            "missing {role:?} {label:?} in:\n{}",
            tree.summary()
        );
    }
    assert_eq!(state("cb-on"), Some(Toggled::True));
    assert_eq!(state("cb-off"), Some(Toggled::False));
    assert_eq!(state("cb-mixed"), Some(Toggled::Mixed));
    assert_eq!(state("sw"), Some(Toggled::True));
    assert!(
        tree.find_by_author_id("cb-disabled")
            .is_some_and(|n| n.is_disabled())
    );
    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}

/// The locale is process-wide, so the keyboard tests take turns.
static LOCALE: Mutex<()> = Mutex::new(());

struct GroupHost {
    picked: Rc<Cell<usize>>,
}

impl Render for GroupHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let picked = self.picked.clone();
        div()
            .child(
                RadioGroup::new("keys", Some(self.picked.get()))
                    .label(Msg::literal("Keys"))
                    .option(Msg::literal("A"))
                    .option(Msg::literal("B"))
                    .disabled_option(Msg::literal("C"))
                    .option(Msg::literal("D"))
                    .on_change(move |i, window, _| {
                        picked.set(i);
                        window.refresh();
                    }),
            )
            .child(div().id("after").focusable().tab_stop(true).child("after"))
    }
}

fn settle(visual: &mut VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    visual.run_until_parked();
}

fn press(visual: &mut VisualTestContext, keys: &str) {
    visual.simulate_keystrokes(keys);
    settle(visual);
}

fn group(cx: &mut TestAppContext, start: usize) -> (Rc<Cell<usize>>, VisualTestContext) {
    let picked = Rc::new(Cell::new(start));
    let p = picked.clone();
    let (_, mut visual) = cx.add_window_view(move |_, _| GroupHost { picked: p });
    settle(&mut visual);
    // A bare test window binds no Tab key, so move focus as that binding would.
    visual.update(|window, cx| window.focus_next(cx));
    settle(&mut visual);
    (picked, visual)
}

#[test]
fn radio_group_is_one_tab_stop_and_arrows_skip_disabled() {
    let _turn = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
    let mut cx = TestAppContext::single();
    let (picked, mut visual) = group(&mut cx, 1);
    press(&mut visual, "down");
    assert_eq!(picked.get(), 3, "Tab lands on B; Down skips disabled C");
    press(&mut visual, "down");
    assert_eq!(picked.get(), 0, "Down wraps to the first radio");
    press(&mut visual, "end");
    assert_eq!(picked.get(), 3);
    press(&mut visual, "home");
    assert_eq!(picked.get(), 0);
    visual.update(|window, cx| window.focus_next(cx));
    settle(&mut visual);
    press(&mut visual, "down");
    assert_eq!(picked.get(), 0, "a second Tab leaves the group");
}

#[test]
fn radio_group_rtl_locale_swaps_left_and_right() {
    let _turn = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
    greece_ui::i18n::register_ftl("ar", "greece-radio-x = x").expect("ftl parses");
    greece_ui::i18n::set_locale("ar").expect("locale parses");
    let mut cx = TestAppContext::single();
    let (picked, mut visual) = group(&mut cx, 0);
    press(&mut visual, "left");
    assert_eq!(picked.get(), 1, "in RTL, Left picks the next radio");
    press(&mut visual, "right");
    assert_eq!(picked.get(), 0, "in RTL, Right picks the previous radio");
    greece_ui::i18n::set_locale("en-US").expect("locale parses");
}
