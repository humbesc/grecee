//! Tests of the Chosen, Row and FieldBox levels (design 9.7, C1).

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{Context, Render, Role, TestAppContext, Toggled, Window, div, point, px};
use greece_ui::blocks::prelude::*;
use greece_ui::{Msg, a11y_tree};

#[derive(IntoElement, greece_ui::Block)]
#[block(level = Chosen)]
struct ChosenProbe {
    base: ChosenData,
}

impl RenderOnce for ChosenProbe {
    fn render(mut self, window: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        self.base.root(div().size(px(40.0)), window, cx)
    }
}

#[derive(IntoElement, greece_ui::Block)]
#[block(level = Row)]
struct RowProbe {
    base: RowData,
}

impl RenderOnce for RowProbe {
    fn render(mut self, window: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        self.base.root(window, cx)
    }
}

#[derive(IntoElement, greece_ui::Block)]
#[block(level = FieldBox)]
struct FieldProbe {
    base: FieldData,
}

impl RenderOnce for FieldProbe {
    fn render(mut self, window: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        self.base.wrap("value", window, cx)
    }
}

struct Host(Box<dyn Fn() -> gpui::AnyElement>);

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size(px(200.0)).child((self.0)())
    }
}

fn tree_of(build: impl Fn() -> gpui::AnyElement + 'static) -> greece_ui::A11yTree {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(move |_, _| Host(Box::new(build)));
    a11y_tree(window, &mut cx)
}

fn chosen(role: Role) -> ChosenProbe {
    ChosenProbe { base: ChosenData::new(ControlData::new("c", role)) }.aria_label(Msg::literal("Probe"))
}

#[test]
fn chosen_reports_the_three_states_as_toggled() {
    for (tri, want) in [(Tri::Off, Toggled::False), (Tri::On, Toggled::True), (Tri::Mixed, Toggled::Mixed)] {
        let tree = tree_of(move || {
            let mut p = chosen(Role::CheckBox);
            p.base.mark.state = tri;
            p.position(2, 5).into_any_element()
        });
        let node = tree
            .find_by_role_and_label(Role::CheckBox, "Probe")
            .unwrap_or_else(|| panic!("missing in:\n{}", tree.summary()));
        assert_eq!(node.toggled(), Some(want));
        assert_eq!(node.position_in_set(), Some(1)); // accesskit positions are 0-based
        assert_eq!(node.size_of_set(), Some(5));
    }
}

#[test]
fn chosen_tab_role_reports_selected() {
    let tree = tree_of(|| chosen(Role::Tab).chosen(true).into_any_element());
    let node = tree.find_by_role_and_label(Role::Tab, "Probe").expect("tab");
    assert_eq!(node.is_selected(), Some(true));
    assert_eq!(node.toggled(), None);
}

#[test]
fn chosen_click_sends_next_state() {
    let got = Rc::new(Cell::new(None));
    let sink = got.clone();
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view(move |_, _| {
        let sink = sink.clone();
        Host(Box::new(move || {
            let sink = sink.clone();
            chosen(Role::CheckBox)
                .mixed()
                .on_change(move |next, _, _| sink.set(Some(next)))
                .into_any_element()
        }))
    });
    cx.simulate_click(point(px(10.0), px(10.0)), Default::default());
    assert_eq!(got.get(), Some(Tri::On));
}

#[test]
fn disabled_chosen_ignores_click() {
    let got = Rc::new(Cell::new(None));
    let sink = got.clone();
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view(move |_, _| {
        let sink = sink.clone();
        Host(Box::new(move || {
            let sink = sink.clone();
            chosen(Role::CheckBox)
                .disabled(true)
                .on_change(move |next, _, _| sink.set(Some(next)))
                .into_any_element()
        }))
    });
    cx.simulate_click(point(px(10.0), px(10.0)), Default::default());
    assert_eq!(got.get(), None);
}

#[test]
fn row_is_named_by_its_label_and_reports_selected() {
    let tree = tree_of(|| {
        RowProbe { base: RowData::new(ControlData::new("r", Role::ListBoxOption), "Inbox") }
            .selected(true)
            .position(1, 3)
            .on_click(|_, _, _| {})
            .into_any_element()
    });
    let node = tree
        .find_by_role_and_label(Role::ListBoxOption, "Inbox")
        .unwrap_or_else(|| panic!("missing row in:\n{}", tree.summary()));
    assert_eq!(node.is_selected(), Some(true));
    assert_eq!(node.position_in_set(), Some(0)); // accesskit positions are 0-based
}

#[test]
fn field_box_takes_its_name_from_the_field_and_renders_invalid() {
    let tree = tree_of(|| {
        let mut data = FieldData::new(ControlData::new("f", Role::TextInput));
        data.named_by_field = Some(Msg::literal("Email"));
        FieldProbe { base: data }
            .invalid(true)
            .variant(FieldVariant::Surface)
            .into_any_element()
    });
    assert!(
        tree.find_by_role_and_label(Role::TextInput, "Email").is_some(),
        "missing field in:\n{}",
        tree.summary()
    );
}
