//! Phase 6 T4: overlay enter and exit are on by default (design 6.6). Reduced motion removes
//! the surface in one frame and gives focus back, a normal exit keeps it through the fade and
//! then removes it once, and the tooltip bubble has the Tooltip role.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    App, Context, FocusHandle, Render, Role, TestAppContext, VisualTestContext, Window, div, px,
};
use greece_ui::blocks::prelude::*;
use greece_ui::motion::ReduceMotion;
use greece_ui::{Modal, Msg, Tooltip, a11y_tree};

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

struct Root {
    focus: FocusHandle,
    seen: Rc<RefCell<Option<DisclosureHandle>>>,
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let overlay = OverlayData::new("pop").surface_label(Msg::literal("Pop")).default_open(true);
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

fn mount(app: &mut TestAppContext) -> Mounted {
    let seen = Rc::new(RefCell::new(None));
    let s = seen.clone();
    let (view, cx) = app.add_window_view(move |_, cx| Root { focus: cx.focus_handle(), seen: s });
    let cx = cx.clone();
    let focus = view.read_with(&cx, |r, _| r.focus.clone());
    cx.run_until_parked();
    Mounted { cx, focus, seen, view }
}

impl Mounted {
    fn handle(&self) -> DisclosureHandle {
        self.seen.borrow().clone().expect("rendered")
    }

    fn frame(&mut self) {
        self.cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        self.cx.run_until_parked();
    }

    fn has_surface(&mut self) -> bool {
        self.frame();
        let tree = a11y_tree(self.view.clone(), &mut self.cx.clone());
        tree.find_by_role_and_label(Role::Dialog, "Pop").is_some()
    }
}

#[test]
fn exit_under_reduced_motion_is_instant_and_returns_focus() {
    let mut app = TestAppContext::single();
    app.update(|cx| cx.set_global(ReduceMotion::Reduce));
    let mut m = mount(&mut app);
    m.cx.update(|window, cx| window.focus(&m.focus, cx));
    assert!(m.has_surface());
    let h = m.handle();
    m.cx.update(|_, cx| h.close(cx));
    assert!(!m.has_surface(), "gone after one frame, no exit to wait for");
    assert!(m.cx.update(|window, _| m.focus.is_focused(window)), "focus is back on the trigger");
}

#[test]
fn exit_runs_once_then_unmounts_and_enter_runs_again() {
    let mut app = TestAppContext::single();
    let mut m = mount(&mut app);
    assert!(m.has_surface());
    let h = m.handle();
    m.cx.update(|_, cx| h.close(cx));
    assert!(m.has_surface(), "still mounted while the Exit channel runs");
    let mut gone = false;
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(30));
        if !m.has_surface() {
            gone = true;
            break;
        }
    }
    assert!(gone, "unmounted once the Exit channel rests");
    m.cx.update(|_, cx| h.open(cx));
    assert!(m.has_surface(), "opening mounts at once and fades in");
}

struct TipRoot;

impl Render for TipRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(300.0)).child(
            Tooltip::with_id("tip", Msg::literal("Hint")).open(true).child(div().size(px(20.0))),
        )
    }
}

#[test]
fn tooltip_bubble_has_the_tooltip_role_not_dialog() {
    let mut app = TestAppContext::single();
    app.update(|cx| cx.set_global(ReduceMotion::Reduce));
    let (view, cx) = app.add_window_view(|_, _| TipRoot);
    let mut cx = cx.clone();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = a11y_tree(view, &mut cx);
    assert!(tree.find_by_role_and_label(Role::Tooltip, "Hint").is_some(), "{}", tree.summary());
    assert!(tree.find_by_role_and_label(Role::Dialog, "Hint").is_none(), "{}", tree.summary());
}

struct ModalRoot {
    open: Rc<Cell<bool>>,
}

impl Render for ModalRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size(px(400.0))
            .child(Modal::new("m", Msg::literal("Sure?")).open(self.open.get()).child("Body"))
    }
}

#[test]
fn modal_open_false_unmounts_in_one_frame_under_reduced_motion() {
    let mut app = TestAppContext::single();
    app.update(|cx| cx.set_global(ReduceMotion::Reduce));
    let open = Rc::new(Cell::new(true));
    let o = open.clone();
    let (view, cx) = app.add_window_view(move |_, _| ModalRoot { open: o });
    let mut cx = cx.clone();
    let mut has = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        a11y_tree(view.clone(), &mut cx.clone()).find_by_role_and_label(Role::Dialog, "Sure?").is_some()
    };
    assert!(has(&mut cx));
    open.set(false);
    assert!(!has(&mut cx));
}
