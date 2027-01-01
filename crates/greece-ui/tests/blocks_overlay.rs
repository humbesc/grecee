//! Tests of the Overlay level (design 9.6, O1b): keyed and controlled open agree, Escape
//! closes and returns focus, each opening gets a new generation, and the Exit rule of 6.6
//! rule 5 removes the surface in one frame under reduced motion.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, Context, FocusHandle, Render, Role, TestAppContext, VisualTestContext, Window, div, px,
};
use greece_ui::blocks::prelude::*;
use greece_ui::motion::ReduceMotion;
use greece_ui::theme::{Ease, Motion};
use greece_ui::{Msg, a11y_tree};

#[derive(IntoElement, greece_ui::Block)]
#[block(level = Overlay, field = overlay)]
struct Pop {
    overlay: OverlayData,
    trigger: FocusHandle,
    seen: Rc<RefCell<Option<DisclosureHandle>>>,
}

impl RenderOnce for Pop {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        *self.seen.borrow_mut() = Some(self.overlay.state(window, cx));
        let trigger = div().id("trigger").track_focus(&self.trigger).size(px(20.0));
        let surface = div().size(px(50.0)).child("body");
        self.overlay.host(Some(trigger.into_any_element()), surface.into_any_element(), window, cx)
    }
}

type Build = Box<dyn Fn(OverlayData) -> OverlayData>;

struct Root {
    focus: FocusHandle,
    seen: Rc<RefCell<Option<DisclosureHandle>>>,
    build: Build,
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let overlay = (self.build)(OverlayData::new("pop").surface_label(Msg::literal("Pop")));
        div().size(px(300.0)).child(Pop {
            overlay,
            trigger: self.focus.clone(),
            seen: self.seen.clone(),
        })
    }
}

struct Mounted {
    cx: VisualTestContext,
    focus: FocusHandle,
    seen: Rc<RefCell<Option<DisclosureHandle>>>,
    view: gpui::Entity<Root>,
}

fn mount(app: &mut TestAppContext, build: impl Fn(OverlayData) -> OverlayData + 'static) -> Mounted {
    let seen = Rc::new(RefCell::new(None));
    let s = seen.clone();
    let (view, cx) = app.add_window_view(move |_, cx| Root {
        focus: cx.focus_handle(),
        seen: s,
        build: Box::new(build),
    });
    let cx = cx.clone();
    let focus = view.read_with(&cx, |r, _| r.focus.clone());
    cx.run_until_parked();
    Mounted { cx, focus, seen, view }
}

impl Mounted {
    fn handle(&self) -> DisclosureHandle {
        self.seen.borrow().clone().expect("rendered")
    }

    fn settle(&mut self) {
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
        self.cx.run_until_parked();
    }

    fn has_surface(&mut self) -> bool {
        self.settle();
        let tree = a11y_tree(self.view.clone(), &mut self.cx.clone());
        tree.find_by_role_and_label(Role::Dialog, "Pop").is_some()
    }
}

#[test]
fn keyed_default_and_controlled_open_render_the_same() {
    let mut app = TestAppContext::single();
    let mut keyed = mount(&mut app, |o| o.default_open(true));
    let mut controlled = mount(&mut app, |o| o.open(true));
    let mut closed = mount(&mut app, |o| o);
    assert!(keyed.has_surface());
    assert!(controlled.has_surface());
    assert!(!closed.has_surface());
}

#[test]
fn escape_closes_reports_the_source_and_returns_focus() {
    let mut app = TestAppContext::single();
    let got = Rc::new(Cell::new(None));
    let g = got.clone();
    let mut m = mount(&mut app, move |o| {
        let g = g.clone();
        o.on_dismiss(move |source, _, _| g.set(Some(source)))
    });
    m.cx.update(|window, cx| window.focus(&m.focus, cx));
    let h = m.handle();
    m.cx.update(|_, cx| h.open(cx));
    m.settle();
    assert!(m.cx.update(|_, cx| h.is_open(cx)));
    assert!(!m.cx.update(|window, _| m.focus.is_focused(window)), "the surface claimed focus");

    m.cx.simulate_keystrokes("escape");
    m.settle();
    assert_eq!(got.get(), Some(DismissSource::Escape));
    assert!(!m.cx.update(|_, cx| h.is_open(cx)));
    assert!(m.cx.update(|window, _| m.focus.is_focused(window)), "focus is back on the trigger");
}

#[test]
fn each_opening_gets_a_new_generation() {
    let mut app = TestAppContext::single();
    let m = mount(&mut app, |o| o);
    let h = m.handle();
    let mut cx = m.cx.clone();
    let gens: Vec<u32> = (0..2)
        .map(|_| {
            cx.update(|_, cx| h.open(cx));
            let g = cx.update(|_, cx| h.generation(cx));
            cx.update(|_, cx| h.close(cx));
            g
        })
        .collect();
    assert_eq!(gens, [1, 2]);
}

#[test]
fn exit_rule_unmounts_in_one_frame_under_reduced_motion() {
    let mut app = TestAppContext::single();
    app.update(|cx| cx.set_global(ReduceMotion::Reduce));
    let mut m = mount(&mut app, |o| {
        o.exit(Motion::Curve { ms: 400, ease: Ease::Linear }).default_open(true)
    });
    assert!(m.has_surface());
    let h = m.handle();
    m.cx.update(|_, cx| h.close(cx));
    assert!(!m.has_surface(), "no exit to wait for under reduced motion");
}
