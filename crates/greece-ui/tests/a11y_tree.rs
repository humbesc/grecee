//! Accessibility regression tests for Greece UI primitives.

use gpui::{
    AppContext as _, Context, FocusHandle, ImageFrame, ImageSource, IntoElement, Render, Role,
    Subscription, TestAppContext, Window, div, prelude::*,
};
use greece_ui::blocks::Control as _;
use greece_ui::{
    A11yList, Button, Checkbox, FocusTrap, Icon, Image, Label, Separator, Spinner, Switch,
    TextInput, Tooltip, a11y_tree,
};

struct PrimitiveGallery;

impl Render for PrimitiveGallery {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let frame = ImageFrame::from_bgra(1, 1, vec![0, 0, 0, 255], Default::default())
            .expect("valid test image");
        let image = std::sync::Arc::new(gpui::RenderImage::from_frames([frame]));
        div()
            .flex()
            .flex_col()
            .child(Button::new("save", "Save"))
            .child(
                TextInput::new("name", "Ada")
                    .label("Name")
                    .aria_label("Name"),
            )
            .child(Checkbox::new("agree", true).label("Agree"))
            .child(Switch::new("notifications", false).label("Notifications"))
            .child(Icon::new("icons/star.svg").id("star").aria_label("Star"))
            .child(
                Image::new(ImageSource::Render(image))
                    .id("logo")
                    .alt("Logo"),
            )
            .child(Label::new("Status").id("status"))
            .child(Separator::new().id("separator"))
            .child(Spinner::new().id("spinner"))
            .child(Tooltip::new("Helpful hint").id("tooltip").open(true))
    }
}

#[test]
fn every_primitive_exposes_a_stable_role_and_label() {
    let mut cx = TestAppContext::single();
    let view = cx.new(|_| PrimitiveGallery);
    let tree = a11y_tree(view, &mut cx);

    let cases = [
        (Role::Button, "Save"),
        (Role::TextInput, "Name"),
        (Role::CheckBox, "Agree"),
        (Role::Switch, "Notifications"),
        (Role::Image, "Star"),
        (Role::Image, "Logo"),
        (Role::Label, "Status"),
        (Role::Splitter, "Separator"),
        (Role::ProgressIndicator, "Loading…"),
        (Role::Tooltip, "Helpful hint"),
    ];

    for (role, label) in cases {
        assert!(
            tree.contains_role_and_label(role, label),
            "missing {role:?} {label:?} in:\n{}",
            tree.summary()
        );
    }

    assert_eq!(
        tree.find_by_author_id("save")
            .map(gpui::accesskit::Node::role),
        Some(Role::Button)
    );
    assert_eq!(
        tree.find_by_author_id("name")
            .and_then(gpui::accesskit::Node::label),
        Some("Name")
    );
}

#[derive(Clone)]
struct ListItem {
    id: String,
    label: String,
}

struct ListView {
    kind: String,
    items: Vec<ListItem>,
}

impl Render for ListView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let list = A11yList::new(self.kind.clone(), self.items.len());
        let children = self
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                list.item(div(), item.id.clone(), index)
                    .aria_label(item.label.clone())
                    .child(item.label.clone())
            })
            .collect::<Vec<_>>();
        greece_ui::list_container(
            div(),
            format!("{}-list", self.kind),
            "List",
            self.items.len(),
        )
        .children(children)
    }
}

fn render_list(kind: &str, items: Vec<ListItem>) -> greece_ui::A11yTree {
    let mut cx = TestAppContext::single();
    let view = cx.new(|_| ListView {
        kind: kind.to_string(),
        items,
    });
    a11y_tree(view, &mut cx)
}

#[test]
fn list_items_use_stable_compound_ids_and_one_based_positions() {
    let tree = render_list(
        "task",
        vec![
            ListItem {
                id: "a".into(),
                label: "First".into(),
            },
            ListItem {
                id: "b".into(),
                label: "Second".into(),
            },
            ListItem {
                id: "c".into(),
                label: "Third".into(),
            },
        ],
    );

    for (index, stable_id) in ["a", "b", "c"].into_iter().enumerate() {
        let node = tree
            .find_by_author_id(&format!("task/{stable_id}"))
            .unwrap_or_else(|| panic!("missing list item {stable_id}:\n{}", tree.summary()));
        assert_eq!(node.role(), Role::ListItem);
        assert_eq!(
            node.position_in_set().map(|position| position + 1),
            Some(index + 1)
        );
        assert_eq!(node.size_of_set(), Some(3));
    }
}

mod property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(128))]

        // Feature: greece-framework, Property 11: Accessibility index correctness
        #[test]
        fn property_11_accessibility_index_correctness(
            size in 1usize..12,
            index in 0usize..12,
        ) {
            let index = index % size;
            let items = (0..size)
                .map(|item| ListItem {
                    id: format!("item-{item}"),
                    label: format!("Item {item}"),
                })
                .collect();
            let tree = render_list("property", items);
            let node = tree
                .find_by_author_id(&format!("property/item-{index}"))
                .expect("property list item should be in the accessibility tree");

            prop_assert_eq!(node.position_in_set().map(|position| position + 1), Some(index + 1));
            prop_assert_eq!(node.size_of_set(), Some(size));
        }
    }
}

struct FocusFallbackView {
    root_handle: FocusHandle,
    child_handle: FocusHandle,
    show_child: bool,
    _focus_lost_subscription: Subscription,
}

impl FocusFallbackView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let root_handle = cx.focus_handle().tab_stop(true);
        let child_handle = cx.focus_handle().tab_stop(true);
        let focus_lost_subscription = cx.on_focus_lost(window, |this, window, cx| {
            window.focus(&this.root_handle, cx);
        });
        Self {
            root_handle,
            child_handle,
            show_child: true,
            _focus_lost_subscription: focus_lost_subscription,
        }
    }
}

impl Render for FocusFallbackView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let child = if self.show_child {
            Button::new("child", "Child")
                .focus_handle(&self.child_handle)
                .into_any_element()
        } else {
            div().into_any_element()
        };

        div()
            .id("focus-root")
            .track_focus(&self.root_handle)
            .child(child)
    }
}

#[test]
fn focus_falls_back_to_the_root_when_the_focused_child_is_removed() {
    let mut cx = TestAppContext::single();
    let (view, mut visual) = cx.add_window_view(FocusFallbackView::new);
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    visual.run_until_parked();

    let (root_handle, child_handle) = visual.update(|_, cx| {
        let view = view.read(cx);
        (view.root_handle.clone(), view.child_handle.clone())
    });

    visual.update(|window, cx| {
        window.focus(&child_handle, cx);
        window.refresh();
        window.draw(cx).clear(cx);
    });
    visual.run_until_parked();
    assert_eq!(
        visual.update(|window, cx| window.focused(cx)),
        Some(child_handle)
    );

    visual.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.show_child = false;
            cx.notify();
        });
    });
    visual.run_until_parked_with_frame();
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    visual.run_until_parked();

    assert_eq!(
        visual.update(|window, cx| window.focused(cx)),
        Some(root_handle)
    );
}

struct FocusTrapView {
    first: FocusHandle,
    second: FocusHandle,
    third: FocusHandle,
}

impl FocusTrapView {
    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            first: cx.focus_handle().tab_stop(true),
            second: cx.focus_handle().tab_stop(true),
            third: cx.focus_handle().tab_stop(true),
        }
    }
}

impl Render for FocusTrapView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        FocusTrap::new("trap")
            .tab_stops([self.first.clone(), self.second.clone(), self.third.clone()])
            .child(Button::new("first", "First").focus_handle(&self.first))
            .child(Button::new("second", "Second").focus_handle(&self.second))
            .child(Button::new("third", "Third").focus_handle(&self.third))
    }
}

#[test]
fn focus_trap_cycles_tab_and_shift_tab_within_its_children() {
    let mut cx = TestAppContext::single();
    let (view, mut visual) = cx.add_window_view(FocusTrapView::new);
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    visual.run_until_parked();

    let (first, second, third) = visual.update(|_, cx| {
        let view = view.read(cx);
        (view.first.clone(), view.second.clone(), view.third.clone())
    });

    visual.update(|window, cx| window.focus(&second, cx));
    visual.run_until_parked();
    visual.simulate_keystrokes("tab");
    assert_eq!(
        visual.update(|window, cx| window.focused(cx)),
        Some(third.clone())
    );

    visual.simulate_keystrokes("tab");
    assert_eq!(
        visual.update(|window, cx| window.focused(cx)),
        Some(first.clone())
    );

    visual.simulate_keystrokes("shift-tab");
    assert_eq!(visual.update(|window, cx| window.focused(cx)), Some(third));
}
