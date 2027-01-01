//! Accessibility tests for the list group.

use gpui::{Context, IntoElement, Render, Role, TestAppContext, Window, div, prelude::*, px};
use greece_ui::{
    Carousel, EdgeFade, FadeEdge, Lazy, Msg, ScrollAnchor, VirtualList, VirtualListState,
    a11y_lint, a11y_tree,
};

const ROWS: usize = 1000;

struct ListGallery {
    rows: VirtualListState,
    handle: gpui::ScrollHandle,
}

impl Render for ListGallery {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(400.0))
            .flex()
            .flex_col()
            .child(
                div().h(px(200.0)).child(
                    VirtualList::new("songs", &self.rows, Msg::literal("Songs"))
                        .item(|ix, _window, _cx| div().h(px(20.0)).child(format!("Row {ix}"))),
                ),
            )
            .child(
                Carousel::new("albums")
                    .label(Msg::literal("Albums"))
                    .child(div().w(px(300.0)).child("One"))
                    .child(div().w(px(300.0)).child("Two")),
            )
            .child(Lazy::new("lazy", |_, _| div().child("Lazy content")))
            .child(
                div()
                    .relative()
                    .child(ScrollAnchor::new("anchor", &self.handle).child("Anchor"))
                    .child(EdgeFade::new(FadeEdge::Bottom)),
            )
    }
}

fn tree() -> greece_ui::A11yTree {
    greece_ui::i18n::register_ftl("en-US", include_str!("../locales/en-US/list.ftl"))
        .expect("list.ftl parses");
    let mut cx = TestAppContext::single();
    let view = cx.new(|cx| ListGallery {
        rows: VirtualListState::new(cx, ROWS),
        handle: gpui::ScrollHandle::new(),
    });
    a11y_tree(view, &mut cx)
}

#[test]
fn virtual_list_is_a_list_with_positions_and_builds_only_nearby_rows() {
    let tree = tree();
    let list = tree
        .find_by_role_and_label(Role::List, "Songs")
        .unwrap_or_else(|| panic!("no list in:\n{}", tree.summary()));
    assert_eq!(list.size_of_set(), Some(ROWS));

    let rows: Vec<_> = tree
        .nodes()
        .filter(|(_, node)| node.role() == Role::ListItem)
        .collect();
    assert!(!rows.is_empty(), "no rows in:\n{}", tree.summary());
    assert!(rows.len() < ROWS / 10, "built {} rows", rows.len());
    assert!(
        rows.iter()
            .all(|(_, node)| node.size_of_set() == Some(ROWS))
    );
    // Every row states its place, and the places run without gaps from the first row.
    let mut places: Vec<_> = rows
        .iter()
        .map(|(_, node)| node.position_in_set().expect("row has a position"))
        .collect();
    places.sort_unstable();
    let expected: Vec<_> = (places[0]..places[0] + places.len()).collect();
    assert_eq!(places, expected, "{}", tree.summary());
    assert!(places[0] <= 1, "{}", tree.summary());
}

#[test]
fn carousel_is_a_labelled_group_with_named_buttons() {
    let tree = tree();
    assert!(
        tree.contains_role_and_label(Role::Group, "Albums"),
        "{}",
        tree.summary()
    );
    assert!(
        tree.contains_role_and_label(Role::Button, "Previous items"),
        "{}",
        tree.summary()
    );
    assert!(
        tree.contains_role_and_label(Role::Button, "Next items"),
        "{}",
        tree.summary()
    );
}

#[test]
fn the_group_passes_the_generic_accessibility_lint() {
    let tree = tree();
    let problems = a11y_lint(&tree);
    assert!(problems.is_empty(), "{problems:?}\n{}", tree.summary());
}

#[test]
fn virtual_list_is_one_tab_stop_and_keys_scroll_it() {
    use gpui::{AppContext as _, VisualTestContext};
    let mut cx = TestAppContext::single();
    let rows = cx.update(|cx| VirtualListState::new(cx, ROWS));
    let state = rows.clone();
    let (_, mut visual): (_, VisualTestContext) = cx.add_window_view(move |_, _| ListGallery {
        rows: state,
        handle: gpui::ScrollHandle::new(),
    });
    let settle = |v: &mut VisualTestContext| {
        v.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        v.run_until_parked();
    };
    settle(&mut visual);
    // A bare test window binds no Tab key, so move focus as that binding would.
    visual.update(|window, cx| window.focus_next(cx));
    visual.simulate_keystrokes("end");
    settle(&mut visual);
    assert!(rows.first_visible() > 0, "End scrolls to the last rows");
    visual.simulate_keystrokes("home");
    settle(&mut visual);
    assert_eq!(
        rows.first_visible(),
        0,
        "Home scrolls back to the first row"
    );
}
