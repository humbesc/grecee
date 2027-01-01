//! Accessibility tests for the selects group (dropdown, menu button, option card).

use gpui::accesskit::Toggled;
use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Window, div,
};
use greece_ui::blocks::Control as _;
use greece_ui::{Dropdown, MenuButton, Msg, OptionCard, a11y_lint, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(
                Dropdown::new("size", Some(1))
                    .label(Msg::literal("Size"))
                    .option(Msg::literal("Small"))
                    .option(Msg::literal("Medium")),
            )
            .child(
                Dropdown::new("empty", None)
                    .label(Msg::literal("Empty"))
                    .option(Msg::literal("One")),
            )
            .child(
                Dropdown::new("locked", Some(0))
                    .label(Msg::literal("Locked"))
                    .option(Msg::literal("One"))
                    .disabled(true),
            )
            .child(
                MenuButton::new("sort", Msg::literal("Sort by"), Some(0))
                    .option(Msg::literal("Name")),
            )
            .child(
                OptionCard::new("soft", Msg::literal("Soft"), true)
                    .description(Msg::literal("Round corners"))
                    .in_set(1, 2),
            )
            .child(OptionCard::new("sharp", Msg::literal("Sharp"), false).in_set(2, 2))
            .child(OptionCard::new("off", Msg::literal("Off"), false).disabled(true))
    }
}

#[test]
fn selects_are_announced_with_state() {
    greece_ui::i18n::register_ftl("en-US", include_str!("../locales/en-US/select.ftl"))
        .expect("select.ftl parses");
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);

    for (role, label) in [
        (Role::ComboBox, "Size"),
        (Role::ComboBox, "Empty"),
        (Role::ComboBox, "Sort by"),
        (Role::RadioButton, "Soft"),
        (Role::RadioButton, "Sharp"),
    ] {
        assert!(
            tree.contains_role_and_label(role, label),
            "missing {role:?} {label:?} in:\n{}",
            tree.summary()
        );
    }
    let node = |id: &str| tree.find_by_author_id(id).expect(id);
    assert_eq!(node("size").value(), Some("Medium"));
    assert_eq!(node("size").is_expanded(), Some(false));
    assert_eq!(node("empty").placeholder(), Some("Select…"));
    assert!(node("locked").is_disabled());
    assert_eq!(node("soft").toggled(), Some(Toggled::True));
    assert_eq!(node("sharp").toggled(), Some(Toggled::False));
    // AccessKit counts positions from 0.
    assert_eq!(node("soft").position_in_set(), Some(0));
    assert_eq!(node("soft").size_of_set(), Some(2));
    assert_eq!(node("soft").description(), Some("Round corners"));
    assert!(node("off").is_disabled());
    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}

mod option_card_keys {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Mutex;

    use gpui::{
        Context, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement,
        TestAppContext, VisualTestContext, Window, div,
    };
    use greece_ui::blocks::Control as _;
    use greece_ui::{Msg, OptionCard, OptionCardGroup};

    /// The locale is process-wide, so the keyboard tests take turns.
    static LOCALE: Mutex<()> = Mutex::new(());

    struct Host {
        picked: Rc<Cell<usize>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let picked = self.picked.clone();
            div()
                .child(
                    OptionCardGroup::new("cards", Some(self.picked.get()))
                        .label(Msg::literal("Corners"))
                        .card(OptionCard::new("a", Msg::literal("A"), false))
                        .card(OptionCard::new("b", Msg::literal("B"), false))
                        .card(OptionCard::new("c", Msg::literal("C"), false).disabled(true))
                        .card(OptionCard::new("d", Msg::literal("D"), false))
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
        let (_, mut visual) = cx.add_window_view(move |_, _| Host { picked: p });
        settle(&mut visual);
        // A bare test window binds no Tab key, so move focus as that binding would.
        visual.update(|window, cx| window.focus_next(cx));
        settle(&mut visual);
        (picked, visual)
    }

    #[test]
    fn group_is_one_tab_stop_and_keys_move() {
        let _turn = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
        let mut cx = TestAppContext::single();
        let (picked, mut visual) = group(&mut cx, 1);
        press(&mut visual, "down");
        assert_eq!(picked.get(), 3, "Tab lands on B; Down skips disabled C");
        press(&mut visual, "down");
        assert_eq!(picked.get(), 0, "Down wraps");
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
    fn rtl_locale_swaps_left_and_right() {
        let _turn = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
        greece_ui::i18n::register_ftl("ar", "greece-card-x = x").expect("ftl parses");
        greece_ui::i18n::set_locale("ar").expect("locale parses");
        let mut cx = TestAppContext::single();
        let (picked, mut visual) = group(&mut cx, 0);
        press(&mut visual, "left");
        assert_eq!(picked.get(), 1, "in RTL, Left picks the next card");
        press(&mut visual, "right");
        assert_eq!(picked.get(), 0, "in RTL, Right picks the previous card");
        greece_ui::i18n::set_locale("en-US").expect("locale parses");
    }
}
