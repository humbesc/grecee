//! Tests of `ResizeGrip` options (phase 7 prep): every default equals the old
//! behavior, `SidePanel` (the one user) still gets it, and each option works.
//! Bounds are read from the accessibility tree, in device pixels.

use gpui::prelude::*;
use gpui::{Context, Render, Role, TestAppContext, VisualTestContext, Window, div, px};
use greece_ui::blocks::prelude::*;
use greece_ui::theme::ThemeContextExt as _;
use greece_ui::surface::ResizeHandleStyle;
use greece_ui::{A11yTree, Msg, SidePanel};

const LABEL: &str = "Grip";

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

struct Host {
    grip: Box<dyn Fn() -> ResizeGrip>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let grip = (self.grip)().element(cx.theme());
        div().relative().w(px(200.0)).h(px(100.0)).child(grip)
    }
}

fn mount(app: &mut TestAppContext, grip: impl Fn() -> ResizeGrip + 'static) -> VisualTestContext {
    let (_, cx) = app.add_window_view(move |_, _| Host { grip: Box::new(grip) });
    let mut cx = cx.clone();
    settle(&mut cx);
    cx
}

fn new_grip() -> ResizeGrip {
    ResizeGrip::new("grip", Msg::literal(LABEL))
}

/// Width and height of the splitter node.
fn size(visual: &mut VisualTestContext) -> (f64, f64) {
    let t = tree(visual);
    let b = t
        .find_by_role_and_label(Role::Splitter, LABEL)
        .and_then(|n| n.bounds())
        .unwrap_or_else(|| panic!("splitter bounds:\n{}", t.summary()));
    let scale = f64::from(visual.update(|window, _| window.scale_factor()));
    ((b.x1 - b.x0) / scale, (b.y1 - b.y0) / scale)
}

fn focused_is_grip(visual: &mut VisualTestContext) -> bool {
    tree(visual).focused_node().is_some_and(|n| n.role() == Role::Splitter)
}

fn tab(visual: &mut VisualTestContext) {
    visual.update(|window, cx| window.focus_next(cx));
    settle(visual);
}

#[test]
fn default_hit_width_is_the_theme_scrollbar_hit_width() {
    let mut app = TestAppContext::single();
    let want = app.update(|cx| cx.theme().metrics.scrollbar_hit_width);
    let mut v = mount(&mut app, new_grip);
    let (w, h) = size(&mut v);
    assert_eq!((w, h), (f64::from(want), 100.0));
}

#[test]
fn hit_sets_the_width_and_the_height_for_a_vertical_grip() {
    let mut app = TestAppContext::single();
    let mut v = mount(&mut app, || new_grip().hit(px(5.0)));
    assert_eq!(size(&mut v), (5.0, 100.0));
    let mut v = mount(&mut app, || new_grip().axis(GripAxis::Vertical).hit(px(5.0)));
    assert_eq!(size(&mut v), (200.0, 5.0));
}

#[test]
fn line_position_does_not_change_the_hit_area() {
    let mut app = TestAppContext::single();
    let mut outer = mount(&mut app, || new_grip().line(LinePos::Outer));
    let mut center = mount(&mut app, || new_grip().line(LinePos::Center));
    let mut plain = mount(&mut app, new_grip);
    assert_eq!(size(&mut outer), size(&mut plain));
    assert_eq!(size(&mut center), size(&mut plain));
}

#[test]
fn custom_style_renders_and_keeps_the_hit_area() {
    let mut app = TestAppContext::single();
    let mut v = mount(&mut app, || {
        let style = ResizeHandleStyle { line: gpui::red(), line_width: px(3.0) };
        new_grip().style(style)
    });
    let mut plain = mount(&mut app, new_grip);
    assert_eq!(size(&mut v), size(&mut plain));
}

#[test]
fn tab_reaches_the_grip_by_default_and_not_when_opted_out() {
    let mut app = TestAppContext::single();
    let mut on = mount(&mut app, new_grip);
    tab(&mut on);
    assert!(focused_is_grip(&mut on), "default grip is a tab stop");
    let mut off = mount(&mut app, || new_grip().tab_stop(false));
    tab(&mut off);
    assert!(!focused_is_grip(&mut off), "tab_stop(false) skips the grip");
}

#[test]
fn side_panel_grip_is_unchanged() {
    let mut app = TestAppContext::single();
    let want = app.update(|cx| cx.theme().metrics.scrollbar_hit_width);
    let (_, cx) = app.add_window_view(|_, _| PanelHost);
    let mut v = cx.clone();
    settle(&mut v);
    let t = tree(&mut v);
    let scale = f64::from(v.update(|window, _| window.scale_factor()));
    let b = t
        .find_by_role(Role::Splitter)
        .and_then(|n| n.bounds())
        .unwrap_or_else(|| panic!("panel grip:\n{}", t.summary()));
    assert_eq!((b.x1 - b.x0) / scale, f64::from(want));
}

struct PanelHost;

impl Render for PanelHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().w(px(600.0)).h(px(400.0)).child(SidePanel::new("panel", px(200.0)))
    }
}
