//! Menu keyboard tests: Roving keys, submenu side keys and Ctrl chords.
//!
//! The locale is process-wide, so every test holds `LOCALE` while it runs.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;

use gpui::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext,
    Window, div, px,
};
use greece_ui::{A11yTree, Menu, MenuItem, Msg};

static LOCALE: Mutex<()> = Mutex::new(());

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

fn sub_open(visual: &mut VisualTestContext) -> bool {
    tree(visual).find_by_author_id("child").is_some()
}

/// Rows: apple, cherry (opens a submenu with `child`), banana.
struct Host {
    picked: Rc<RefCell<Vec<&'static str>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let item = |id: &'static str| {
            let picked = self.picked.clone();
            MenuItem::new(id, Msg::literal(id)).on_select(move |_, _| picked.borrow_mut().push(id))
        };
        div().w(px(300.0)).h(px(300.0)).child(
            Menu::new("menu")
                .aria_label(Msg::literal("Fruit"))
                .autofocus(true)
                .item(item("apple"))
                .item(item("banana").submenu_item(item("child")))
                .item(item("cherry")),
        )
    }
}

fn open_menu(cx: &mut TestAppContext) -> (Rc<RefCell<Vec<&'static str>>>, VisualTestContext) {
    let picked = Rc::new(RefCell::new(Vec::new()));
    let (_, mut visual) = cx.add_window_view({
        let picked = picked.clone();
        move |_, _| Host { picked }
    });
    settle(&mut visual);
    (picked, visual)
}

#[test]
fn arrows_home_and_end_move_the_active_row() {
    let _guard = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
    let mut cx = TestAppContext::single();
    let (picked, mut visual) = open_menu(&mut cx);
    press(&mut visual, "end enter");
    press(&mut visual, "home enter");
    press(&mut visual, "home down up enter");
    press(&mut visual, "end up enter");
    assert_eq!(*picked.borrow(), vec!["cherry", "apple", "apple"]);
}

#[test]
fn right_opens_and_left_closes_a_submenu_in_ltr() {
    let _guard = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
    let mut cx = TestAppContext::single();
    let (_, mut visual) = open_menu(&mut cx);
    press(&mut visual, "home down");
    assert!(!sub_open(&mut visual));
    press(&mut visual, "right");
    assert!(sub_open(&mut visual));
    press(&mut visual, "left");
    assert!(!sub_open(&mut visual));
}

#[test]
fn left_opens_and_right_closes_a_submenu_in_rtl() {
    let _guard = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
    greece_ui::i18n::register_ftl("ar", "greece-menu-x = x").expect("ftl parses");
    greece_ui::i18n::set_locale("ar").expect("locale parses");
    let mut cx = TestAppContext::single();
    let (_, mut visual) = open_menu(&mut cx);
    press(&mut visual, "home down");
    press(&mut visual, "right");
    assert!(!sub_open(&mut visual));
    press(&mut visual, "left");
    assert!(sub_open(&mut visual));
    press(&mut visual, "right");
    assert!(!sub_open(&mut visual));
    greece_ui::i18n::set_locale("en-US").expect("locale parses");
}

#[test]
fn ctrl_arrows_neither_open_nor_close_a_submenu() {
    let _guard = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
    let mut cx = TestAppContext::single();
    let (_, mut visual) = open_menu(&mut cx);
    press(&mut visual, "home down");
    press(&mut visual, "ctrl-right");
    assert!(!sub_open(&mut visual));
    press(&mut visual, "right");
    press(&mut visual, "ctrl-left");
    assert!(sub_open(&mut visual));
}
