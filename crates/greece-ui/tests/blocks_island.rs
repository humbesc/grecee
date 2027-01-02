//! p7a: a Button's hover fade re-renders only the Button (its island), not the
//! cached view that owns it. A stretched Button stays inline (old path).

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    Context, Entity, Modifiers, StyleRefinement, TestAppContext, VisualTestContext, Window, div,
    point, px,
};
use greece_ui::blocks::prelude::*;
use greece_ui::{Button, Theme, ThemeContextExt};

struct Host {
    renders: Rc<Cell<u32>>,
    stretch: bool,
    still: bool,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let button = Button::new("go", "Go");
        let button = if self.still { button.still() } else { button };
        let row = div().size_full().flex();
        // A column stretches its children across; a top-left row does not.
        let row = if self.stretch { row.flex_col() } else { row.items_start() };
        row.child(button)
    }
}

struct Root {
    host: Entity<Host>,
}

impl Render for Root {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.host.clone().cached(StyleRefinement::default().size_full()))
    }
}

fn pump(cx: &mut VisualTestContext) {
    for _ in 0..200 {
        let ran = cx.run_frame();
        cx.run_until_parked();
        if !ran {
            break;
        }
    }
}

/// Host renders during one hover in and out of the button at the top left.
fn hover_renders(stretch: bool, still: bool) -> u32 {
    let mut app = TestAppContext::single();
    app.update(|cx| cx.set_theme(Theme::light()));
    let renders = Rc::new(Cell::new(0));
    let r = renders.clone();
    let (_root, mut cx) = app.add_window_view(move |_, cx| Root {
        host: cx.new(|_| Host { renders: r, stretch, still }),
    });
    // The pointer starts at the origin, over the button: move away first.
    cx.simulate_mouse_move(point(px(900.0), px(700.0)), None, Modifiers::default());
    pump(&mut cx);
    let before = renders.get();
    cx.simulate_mouse_move(point(px(5.0), px(5.0)), None, Modifiers::default());
    pump(&mut cx);
    cx.simulate_mouse_move(point(px(900.0), px(700.0)), None, Modifiers::default());
    pump(&mut cx);
    renders.get() - before
}

#[test]
fn a_fade_does_not_render_the_owner() {
    assert_eq!(hover_renders(false, false), 0);
}

#[test]
fn a_stretched_button_stays_inline_and_renders_the_owner() {
    // Inline is the old path: each fade frame renders the owner.
    assert!(hover_renders(true, false) > 0);
}

#[test]
fn a_still_button_hovers_without_the_owner() {
    // No animator: gpui's own hover style redraws the island alone.
    assert_eq!(hover_renders(false, true), 0);
}
