//! Level `overlay`: a trigger plus a hosted surface that opens, dismisses, claims
//! focus and (optionally) fades (design 2.8, 6.6).
//!
//! A component that hosts a surface holds one [`OverlayData`] and calls
//! [`OverlayData::host`] from `render`. `open` is controlled when the caller sets it, else
//! keyed (`default_open`); `on_open_change` fires in both modes.
//!
//! shortcut: `on_open_change` takes `Fn(bool, &mut App)` (the `Disclosure` signature, not
//! the design's `Fn(bool, &mut Window, &mut App)`): `Disclosure` has no window to pass.
//! Upgrade when `Disclosure::on_change` gets one.
//! shortcut: `FocusClaim::FirstItem` only remembers the trigger for the focus return. The
//! component owns its items, so it moves focus to the first one itself.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, Pixels, Point, Role, Window, deferred, div,
};

use crate::blocks::behavior::{
    Anchor, BoundsProbe, Callback, Disclosure, DisclosureHandle, Dismiss, DismissSource, Floating,
};
use crate::blocks::motion::{Animator, Transitions};
use crate::blocks::state::{Scope, Slot};
use crate::blocks::visual::Layer;
use crate::components::overlay::Placement;
use crate::motion::{MotionSettings, Presence};
use crate::msg::Msg;
use crate::theme::{Intent, Motion, ThemeContextExt};

/// Where focus goes when the overlay opens. The trigger gets it back on close
/// when `Disclosure::return_focus` is set (the default here).
#[derive(Clone)]
pub enum FocusClaim {
    /// The surface itself (a dialog, a popover with free content).
    Surface,
    /// The component focuses its first item (a menu). The host does not move focus.
    FirstItem,
    /// A handle the caller owns (a text field in the surface).
    Handle(FocusHandle),
    /// Focus stays where it is (a tooltip).
    Keep,
}

/// Where the surface sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Host {
    /// Next to the trigger, or at a window point when `at` is set (a context menu).
    Anchored { placement: Placement, at: Option<Point<Pixels>> },
    /// Centered in the window; `scrim` draws the scrim and makes a click on it dismiss.
    Centered { scrim: bool },
}

/// Who owns mount and fade (D10).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PresenceOwner {
    /// The host mounts the surface through its Enter and Exit transitions.
    #[default]
    Owned,
    /// The caller owns mount and opacity; `Disclosure::open` is still the caller's.
    Caller(Presence),
}

/// Data every Overlay carries.
#[derive(Clone)]
pub struct OverlayData {
    pub id: ElementId,
    pub disclosure: Disclosure,
    pub dismiss: Dismiss,
    /// Runs after the host closed the overlay because of `DismissSource`.
    pub on_dismiss: Option<Callback<DismissSource>>,
    pub host: Host,
    pub focus: FocusClaim,
    pub presence: PresenceOwner,
    /// Enter and Exit of the surface. `none()` by default.
    pub transitions: Transitions,
    /// The host paints this layer on the surface. `Layer::Clear` leaves painting to the caller.
    pub surface: Layer,
    /// Accessible name of the surface.
    pub label: Option<Msg>,
}

impl AsMut<OverlayData> for OverlayData {
    fn as_mut(&mut self) -> &mut OverlayData {
        self
    }
}

impl OverlayData {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            disclosure: Disclosure { return_focus: true, ..Disclosure::default() },
            dismiss: Dismiss::default(),
            on_dismiss: None,
            host: Host::Anchored { placement: Placement::default(), at: None },
            focus: FocusClaim::Surface,
            presence: PresenceOwner::Owned,
            transitions: Transitions::none(),
            surface: Layer::Popover,
            label: None,
        }
    }

    /// The disclosure handle: `open`, `close` and `toggle` from handlers. Call in render only.
    pub fn state(&self, window: &mut Window, cx: &mut App) -> DisclosureHandle {
        self.disclosure.resolve(&self.id, window, cx)
    }

    /// The trigger, and while mounted the surface wrapped in the host, `Dismiss` and
    /// the focus claim. Hosted keyed state uses `Scope::fresh(generation)`.
    pub fn host(
        &mut self,
        trigger: Option<AnyElement>,
        surface: AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let handle = self.state(window, cx);
        let open = handle.is_open(cx);
        let generation = handle.generation(cx);
        let fade = self.fade(open, window, cx);
        self.track_focus_edges(&handle, open, generation, window, cx);

        let probe = BoundsProbe::new();
        let mut root = div().id(self.id.clone()).relative();
        if self.anchored_to_trigger() {
            root = root.child(probe.element());
        }
        let mut root = root.children(trigger);
        if fade.mounted {
            let focus = self.surface_focus(generation, window, cx);
            let on = self.dismiss_callback(&handle);
            root = root.child(self.place(surface, fade.opacity, &focus, &probe, on, cx));
        }
        root.into_any_element()
    }

    fn anchored_to_trigger(&self) -> bool {
        matches!(self.host, Host::Anchored { at: None, .. })
    }

    /// Mount and opacity. The Exit rule of 6.6 rule 5: when Exit resolves to `Off` the surface
    /// is mounted exactly while open, with no fade state at all. Dormant while
    /// `transitions` is `none()`.
    fn fade(&self, open: bool, window: &mut Window, cx: &mut App) -> Fade {
        if let PresenceOwner::Caller(p) = self.presence {
            return Fade { mounted: p.mounted(), opacity: p.opacity() };
        }
        let settings = MotionSettings::from_app(cx);
        let exit = self.transitions.resolve(Intent::Exit, &cx.theme().motion, &settings);
        if exit.is_none() && self.transitions.resolve(Intent::Enter, &cx.theme().motion, &settings).is_none() {
            return Fade { mounted: open, opacity: 1.0 };
        }
        let scope = Scope::new(&self.id);
        let rest = |_: Intent| if open { 1.0 } else { 0.0 };
        let Some(anim) = Animator::get(&scope, &self.transitions, rest, window, cx) else {
            return Fade { mounted: open, opacity: 1.0 };
        };
        anim.update(cx, |a, cx| {
            a.set(Intent::Enter, f32::from(open));
            a.set(Intent::Exit, f32::from(open));
            a.tick(window, cx);
            let (enter, exit) = (a.drives(Intent::Enter), a.drives(Intent::Exit));
            let opacity = if exit {
                a.amount(Intent::Exit)
            } else if enter {
                a.amount(Intent::Enter)
            } else {
                1.0
            };
            // Without an Exit channel there is nothing to wait for.
            let mounted = open || (exit && opacity > 0.001);
            Fade { mounted, opacity }
        })
    }

    /// Remembers the trigger focus and claims focus on opening; gives it back on closing.
    /// Closing returns focus in the same frame, whether or not the surface is still fading.
    fn track_focus_edges(
        &self,
        handle: &DisclosureHandle,
        open: bool,
        generation: u32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let edges = Scope::new(&self.id).slot(Slot::Part("host"), window, cx, |_, _| Edges::default());
        let (opened, closed) = edges.update(cx, |e, _| {
            let opened = open && e.claimed != generation;
            let closed = !open && e.was_open;
            if opened {
                e.claimed = generation;
            }
            e.was_open = open;
            (opened, closed)
        });
        if opened {
            handle.remember_focus(window, cx);
            match &self.focus {
                FocusClaim::Surface => {
                    let focus = self.surface_focus(generation, window, cx);
                    window.focus(&focus, cx);
                }
                FocusClaim::Handle(h) => window.focus(h, cx),
                FocusClaim::FirstItem | FocusClaim::Keep => {}
            }
        }
        if closed {
            handle.restore_focus(window, cx);
        }
    }

    fn surface_focus(&self, generation: u32, window: &mut Window, cx: &mut App) -> FocusHandle {
        let scope = Scope::new(&self.id).fresh(generation);
        scope.slot(Slot::Focus, window, cx, |_, cx| cx.focus_handle()).read(cx).clone()
    }

    /// Closes, then tells the caller what asked.
    fn dismiss_callback(&self, handle: &DisclosureHandle) -> Callback<DismissSource> {
        let handle = handle.clone();
        let then = self.on_dismiss.clone();
        Rc::new(move |source, window, cx| {
            handle.close(cx);
            if let Some(then) = &then {
                then(source, window, cx);
            }
        })
    }

    /// The surface wrapper in its host.
    fn place(
        &self,
        surface: AnyElement,
        opacity: f32,
        focus: &FocusHandle,
        probe: &BoundsProbe,
        on: Callback<DismissSource>,
        cx: &App,
    ) -> AnyElement {
        let mut dismiss = self.dismiss.clone();
        if dismiss.exclude.is_none() && self.anchored_to_trigger() {
            dismiss.exclude = Some(probe.cell());
        }
        let mut wrap = div()
            .id((self.id.clone(), "surface"))
            .role(Role::Dialog)
            .track_focus(focus)
            .opacity(opacity);
        // A surface that keeps focus (a tooltip) is passive: it must not take
        // the hover from its trigger, or it would close itself as it opens.
        if !matches!(self.focus, FocusClaim::Keep) {
            wrap = wrap.occlude();
        }
        if let Some(label) = &self.label {
            wrap = wrap.aria_label(label.resolve());
        }
        match self.host {
            Host::Anchored { placement, at } => {
                let wrap = dismiss.attach(self.surface.paint(wrap, cx), on).child(surface);
                let anchor = at.map_or_else(|| Anchor::Bounds(probe.clone()), Anchor::Point);
                Floating::new(anchor, placement, cx).render(wrap).into_any_element()
            }
            Host::Centered { scrim } => {
                // The scrim is the only "outside" here, so no second outside handler.
                dismiss.outside = false;
                let wrap = dismiss
                    .attach(self.surface.paint(wrap, cx), on.clone())
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(surface);
                let allowed = scrim && self.dismiss.allows(DismissSource::Scrim);
                let mut backdrop = div()
                    .id((self.id.clone(), "backdrop"))
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .occlude()
                    .on_scroll(|_, _, cx| cx.stop_propagation());
                if scrim {
                    backdrop = Layer::Scrim.paint(backdrop, cx).opacity(opacity);
                }
                if allowed {
                    backdrop = backdrop.on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                        on(DismissSource::Scrim, window, cx);
                    });
                }
                deferred(backdrop.child(wrap)).into_any_element()
            }
        }
    }
}

struct Fade {
    mounted: bool,
    opacity: f32,
}

/// Open and close edges seen by the host, so focus moves once per opening.
#[derive(Default)]
struct Edges {
    claimed: u32,
    was_open: bool,
}

/// Builders of the overlay level. Implemented by `#[derive(Block)]`.
pub trait Overlay: Sized {
    /// Accessor to the overlay data.
    fn overlay_mut(&mut self) -> &mut OverlayData;

    /// Controlled open state (D9).
    fn open(mut self, open: bool) -> Self {
        self.overlay_mut().disclosure.open = Some(open);
        self
    }

    /// Initial open state when `open` is not set.
    fn default_open(mut self, open: bool) -> Self {
        self.overlay_mut().disclosure.default_open = open;
        self
    }

    /// Runs when the open state changes, in both controlled and keyed mode.
    fn on_open_change(mut self, f: impl Fn(bool, &mut App) + 'static) -> Self {
        self.overlay_mut().disclosure.on_change = Some(Rc::new(f));
        self
    }

    /// Runs after Escape, an outside click or the scrim closed the overlay.
    fn on_dismiss(mut self, f: impl Fn(DismissSource, &mut Window, &mut App) + 'static) -> Self {
        self.overlay_mut().on_dismiss = Some(Rc::new(f));
        self
    }

    /// Which sides dismiss.
    fn dismiss_on(mut self, dismiss: Dismiss) -> Self {
        self.overlay_mut().dismiss = dismiss;
        self
    }

    /// Side and alignment next to the trigger. Switches an anchored host only.
    fn placement(mut self, p: Placement) -> Self {
        if let Host::Anchored { placement, .. } = &mut self.overlay_mut().host {
            *placement = p;
        }
        self
    }

    /// Where the surface sits.
    fn host_at(mut self, host: Host) -> Self {
        self.overlay_mut().host = host;
        self
    }

    /// Where focus goes on open.
    fn focus_claim(mut self, c: FocusClaim) -> Self {
        self.overlay_mut().focus = c;
        self
    }

    /// The caller owns mount and fade (D10).
    fn presence(mut self, p: &Presence) -> Self {
        self.overlay_mut().presence = PresenceOwner::Caller(*p);
        self
    }

    /// The layer the host paints on the surface.
    fn surface_layer(mut self, layer: Layer) -> Self {
        self.overlay_mut().surface = layer;
        self
    }

    /// Accessible name of the surface.
    fn surface_label(mut self, label: impl Into<Msg>) -> Self {
        self.overlay_mut().label = Some(label.into());
        self
    }

    /// The Enter motion of the surface. `Frame::transition` never touches it (M11).
    fn enter(mut self, motion: Motion) -> Self {
        set_motion(self.overlay_mut(), Intent::Enter, motion);
        self
    }

    /// The Exit motion of the surface.
    fn exit(mut self, motion: Motion) -> Self {
        set_motion(self.overlay_mut(), Intent::Exit, motion);
        self
    }

    /// Enter and Exit off for the surface. `Frame::still` only stops the trigger box.
    fn surface_still(mut self) -> Self {
        let data = self.overlay_mut();
        data.transitions = Transitions::overlay();
        data.transitions.still();
        self
    }
}

/// Opting in to one intent brings both overlay intents, the theme deciding the other.
fn set_motion(data: &mut OverlayData, intent: Intent, motion: Motion) {
    if data.transitions.is_empty() {
        data.transitions = Transitions::overlay();
    }
    data.transitions.set(intent, motion);
}

impl Overlay for OverlayData {
    fn overlay_mut(&mut self) -> &mut OverlayData {
        self
    }
}
