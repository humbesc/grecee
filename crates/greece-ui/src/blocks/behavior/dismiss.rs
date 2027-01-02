//! Behavior block `dismiss`: Escape, outside click and scrim in one place (design 4.2).

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Bounds, InteractiveElement, Pixels, Window, div};

/// What asked the overlay to close.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DismissSource {
    /// The Escape key.
    Escape,
    /// A click outside the surface.
    Outside,
    /// A click on the scrim.
    Scrim,
}

/// `Fn(A, &mut Window, &mut App)`, the handler alias components redeclared.
pub type Callback<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

/// Which sources dismiss, and the trigger area that does not count as "outside".
#[derive(Clone)]
pub struct Dismiss {
    pub escape: bool,
    pub outside: bool,
    pub scrim: bool,
    /// Bounds of the trigger; a click inside it is not an outside click.
    pub exclude: Option<Rc<Cell<Bounds<Pixels>>>>,
}

impl Default for Dismiss {
    fn default() -> Self {
        Self { escape: true, outside: true, scrim: true, exclude: None }
    }
}

impl Dismiss {
    /// Whether `source` may dismiss.
    pub fn allows(&self, source: DismissSource) -> bool {
        match source {
            DismissSource::Escape => self.escape,
            DismissSource::Outside => self.outside,
            DismissSource::Scrim => self.scrim,
        }
    }

    /// Adds Escape (stops propagation) and outside-click handlers to `el`.
    pub fn attach<E: InteractiveElement>(&self, mut el: E, on: Callback<DismissSource>) -> E {
        if self.escape {
            let on = on.clone();
            el = el.on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    on(DismissSource::Escape, window, cx);
                }
            });
        }
        if self.outside {
            let exclude = self.exclude.clone();
            el = el.on_mouse_down_out(move |event, window, cx| {
                let inside = exclude.as_ref().is_some_and(|b| b.get().contains(&event.position));
                if !inside {
                    on(DismissSource::Outside, window, cx);
                }
            });
        }
        el
    }

    /// A full-window click shield: it takes wheel and clicks so nothing behind scrolls,
    /// and any click on it dismisses as `Outside`. Place it in a `deferred` under the surface.
    pub fn shield(&self, window: &Window, on: Callback<DismissSource>) -> impl IntoElement {
        let size = window.viewport_size();
        let live = self.outside;
        div()
            .id("dismiss-shield")
            .w(size.width)
            .h(size.height)
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_any_mouse_down(move |_, window, cx| {
                cx.stop_propagation();
                if live {
                    on(DismissSource::Outside, window, cx);
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{
        Bounds, Context, FocusHandle, Modifiers, Render, TestAppContext, VisualTestContext,
        point, px, size,
    };

    use super::*;

    type Log = Rc<RefCell<Vec<DismissSource>>>;

    struct Stub {
        dismiss: Dismiss,
        log: Log,
        focus: FocusHandle,
    }

    impl Render for Stub {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.log.clone();
            let on: Callback<DismissSource> = Rc::new(move |s, _, _| log.borrow_mut().push(s));
            let surface = self.dismiss.attach(
                div().id("surface").size(px(50.0)).track_focus(&self.focus),
                on,
            );
            div().size(px(400.0)).child(surface)
        }
    }

    fn mount(cx: &mut TestAppContext, dismiss: Dismiss) -> (VisualTestContext, Log) {
        let log = Log::default();
        let l = log.clone();
        let (view, vcx) = cx.add_window_view(move |_, cx| Stub {
            dismiss,
            log: l,
            focus: cx.focus_handle(),
        });
        let mut vcx = vcx.clone();
        let focus = view.read_with(&vcx, |s, _| s.focus.clone());
        vcx.update(|window, cx| window.focus(&focus, cx));
        vcx.run_until_parked();
        (vcx, log)
    }

    fn away() -> gpui::Point<Pixels> {
        point(px(300.0), px(300.0))
    }

    #[test]
    fn escape_and_outside_click_dismiss() {
        let mut cx = TestAppContext::single();
        let (mut v, log) = mount(&mut cx, Dismiss::default());
        v.simulate_keystrokes("escape");
        v.simulate_click(away(), Modifiers::default());
        assert_eq!(*log.borrow(), [DismissSource::Escape, DismissSource::Outside]);
    }

    #[test]
    fn a_click_inside_the_surface_does_not_dismiss() {
        let mut cx = TestAppContext::single();
        let (mut v, log) = mount(&mut cx, Dismiss::default());
        v.simulate_click(point(px(10.0), px(10.0)), Modifiers::default());
        assert!(log.borrow().is_empty());
    }

    #[test]
    fn excluded_trigger_and_disabled_sources_do_not_dismiss() {
        let mut cx = TestAppContext::single();
        let trigger = Rc::new(Cell::new(Bounds::new(away(), size(px(20.0), px(20.0)))));
        let d = Dismiss { escape: false, exclude: Some(trigger), ..Default::default() };
        let (mut v, log) = mount(&mut cx, d);
        v.simulate_keystrokes("escape");
        v.simulate_click(away() + point(px(5.0), px(5.0)), Modifiers::default());
        assert!(log.borrow().is_empty());
    }

    #[test]
    fn policy_allows() {
        let d = Dismiss { escape: false, ..Default::default() };
        assert!(!d.allows(DismissSource::Escape));
        assert!(d.allows(DismissSource::Outside) && d.allows(DismissSource::Scrim));
    }
}
