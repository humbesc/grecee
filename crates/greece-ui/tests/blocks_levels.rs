//! Tests of the Frame, Control and Pressable levels (design 9.4): one gpui
//! test per level, and the one-hover-listener rule (2.5 rule 6).

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Context, Modifiers, Render, Role, TestAppContext, Window, div, point, px};
use greece_ui::blocks::prelude::*;
use greece_ui::{Msg, ThemeContextExt, a11y_tree};

#[derive(IntoElement, greece_ui::Block)]
#[block(level = Frame)]
struct FrameProbe {
    base: FrameData,
}

impl RenderOnce for FrameProbe {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        self.base.paint(div().size(px(40.0)), &theme, cx)
    }
}

#[derive(IntoElement, greece_ui::Block)]
#[block(level = Control)]
struct ControlProbe {
    base: ControlData,
}

impl RenderOnce for ControlProbe {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.base.wire(div().size(px(40.0)), window, cx)
    }
}

#[derive(IntoElement, greece_ui::Block)]
#[block(level = Pressable)]
struct PressProbe {
    base: PressData,
}

impl RenderOnce for PressProbe {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.base.root(div().size(px(40.0)), window, cx)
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

#[test]
fn frame_level_builders_render() {
    let tree = tree_of(|| {
        FrameProbe {
            base: FrameData::default(),
        }
        .size(Size::Lg)
        .pad(Spacing::S2)
        .spacing(Spacing::S1)
        .into_any_element()
    });
    assert!(tree.nodes().count() > 0);
}

#[test]
fn control_level_has_role_name_and_disabled() {
    let tree = tree_of(|| {
        ControlProbe {
            base: ControlData::new("ctl", Role::Button),
        }
        .aria_label(Msg::literal("Probe"))
        .disabled(true)
        .into_any_element()
    });
    let node = tree
        .find_by_role_and_label(Role::Button, "Probe")
        .unwrap_or_else(|| panic!("missing control in:\n{}", tree.summary()));
    assert!(node.is_disabled());
}

#[test]
fn pressable_level_has_role_name_and_expanded() {
    let tree = tree_of(|| {
        PressProbe {
            base: PressData::new(ControlData::new("press", Role::Button)),
        }
        .aria_label(Msg::literal("Press me"))
        .expanded(true)
        .on_click(|_, _, _| {})
        .into_any_element()
    });
    let node = tree
        .find_by_role_and_label(Role::Button, "Press me")
        .unwrap_or_else(|| panic!("missing pressable in:\n{}", tree.summary()));
    assert_eq!(node.is_expanded(), Some(true));
}

/// Two subscribers share the one gpui listener; a second raw `on_hover`
/// would trip gpui's debug_assert. Also checks both modes render.
#[test]
fn two_hover_subscribers_share_one_listener() {
    for always in [false, true] {
        let first = Rc::new(Cell::new(0u32));
        let second = Rc::new(Cell::new(0u32));
        let (a, b) = (first.clone(), second.clone());
        let mut app = TestAppContext::single();
        let (_view, mut cx) = app.add_window_view(move |_, _| {
            let (a, b) = (a.clone(), b.clone());
            Host(Box::new(move || {
                let (a, b) = (a.clone(), b.clone());
                let mut probe = PressProbe {
                    base: PressData::new(ControlData::new("hov", Role::Button)),
                }
                .aria_label(Msg::literal("Hover"))
                .on_hover(move |_, _, _| a.set(a.get() + 1))
                .on_hover(move |_, _, _| b.set(b.get() + 1));
                if always {
                    probe = probe.hover_always();
                }
                probe.into_any_element()
            }))
        });
        // The pointer starts at the origin, over the control: move away, then in.
        cx.simulate_mouse_move(point(px(150.0), px(150.0)), None, Modifiers::default());
        cx.simulate_mouse_move(point(px(10.0), px(10.0)), None, Modifiers::default());
        assert!(first.get() > 0, "first subscriber never called");
        assert_eq!(first.get(), second.get());
    }
}
