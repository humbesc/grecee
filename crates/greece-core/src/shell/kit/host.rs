//! The host: `Render` and the full `Shell` contract, implemented once.

use crate::app::TitleBarContent;
use crate::bar::BarContent;
use crate::layout::LayoutContext;
use crate::motion::{MotionSettings, request_frame_if_needed};
use crate::room::{AppWidth, Breakpoints, Room};
use crate::shell::{
    Footing, RegionOverrides, Shell, ShellCapabilities, ShellChrome, ShellContent, ShellFooting,
    ShellId, ShellRegions, ShellResponsive, TitleBarOptions, router_navigation,
};
use gpui::{AnyElement, AnyView, App, Context, IntoElement, Render, Window};
use std::time::Instant;

use super::frame::Env;
use super::modules::Modules;
use super::parts::{Parts, ShellCx};
use super::spec::SpecLayout;
use super::updater::Updater;
use super::width::settle_room;

/// The small trait a bespoke shell implements. Everything else is the host's job.
pub trait ShellLayout: 'static {
    /// Arranges the parts of the shell. Called once per frame.
    fn compose(&mut self, parts: &mut Parts, cx: &mut ShellCx) -> AnyElement;
}

/// A shell made of modules, arranged by a [`ShellLayout`].
///
/// The host owns what every shell repeats: the content slot, breakpoints,
/// the room feedback loop, the published [`LayoutContext`], router state,
/// title bar data and the footing report. It implements `Render` and every
/// shell role trait once, so a shell author never writes them.
pub struct ShellHost<L: ShellLayout = SpecLayout> {
    id: ShellId,
    layout: L,
    modules: Modules,
    breakpoints: Breakpoints,
    room: Room,
    room_initialized: bool,
    app_width: AppWidth,
    last_tick: Option<Instant>,
}

impl<L: ShellLayout> ShellHost<L> {
    /// Creates a host for `modules`, arranged by `layout`.
    pub fn from_parts(id: ShellId, modules: Modules, layout: L) -> Self {
        Self {
            id,
            layout,
            modules,
            breakpoints: Breakpoints::default(),
            room: Room::Narrow,
            room_initialized: false,
            app_width: AppWidth::Narrow,
            last_tick: None,
        }
    }

    /// The modules this shell is made of.
    pub fn modules(&self) -> &Modules {
        &self.modules
    }

    /// The modules this shell is made of, mutably.
    pub fn modules_mut(&mut self) -> &mut Modules {
        &mut self.modules
    }

    /// Sets breakpoints used to classify the content area and the window.
    pub fn with_breakpoints(mut self, breakpoints: Breakpoints) -> Self {
        self.breakpoints = breakpoints;
        self
    }

    /// Sets the initial content view.
    pub fn with_content(mut self, content: impl Into<AnyView>) -> Self {
        self.modules.set_content(content.into());
        self
    }

    /// The breakpoints in use.
    pub fn breakpoint_config(&self) -> Breakpoints {
        self.breakpoints
    }

    /// The room used to resolve behaviors for the current layout.
    pub fn behavior_room(&self) -> Room {
        self.room
    }

    /// The full-application width class used for side-region decisions.
    pub fn app_width(&self) -> AppWidth {
        self.app_width
    }

    /// Facts for `viewport` at `room`.
    pub(super) fn env(&self, viewport: gpui::Size<gpui::Pixels>, room: Room) -> Env {
        Env::new(viewport, self.breakpoints, room)
    }

    fn resolve_room(&mut self, viewport: gpui::Size<gpui::Pixels>) {
        let start = if self.room_initialized {
            self.room
        } else {
            Room::from_width(viewport.width.as_f32(), &self.breakpoints)
        };
        let breakpoints = self.breakpoints;
        let app_width = self.app_width;
        let modules = &mut self.modules;
        let room = settle_room(start, |room| {
            // The dynamic limits belong to the candidate room. Publishing
            // them before measuring keeps the room/content feedback
            // deterministic.
            let env = Env {
                app_width,
                ..Env::new(viewport, breakpoints, room)
            };
            modules.publish_available(&env);
            Room::from_width(modules.content_width(&env).as_f32(), &breakpoints)
        });
        self.room = room;
        self.room_initialized = true;
        let env = Env {
            app_width,
            ..Env::new(viewport, breakpoints, room)
        };
        self.modules.publish_available(&env);
    }
}

impl<L: ShellLayout> Render for ShellHost<L> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        self.app_width = AppWidth::from_width(viewport.width.as_f32(), &self.breakpoints);
        self.modules.sync(cx, self.app_width);
        let env = self.env(viewport, self.room);
        self.modules.publish_available(&env);
        self.resolve_room(viewport);

        let now = Instant::now();
        let dt = self
            .last_tick
            .map(|last| now.duration_since(last).as_secs_f32().min(0.1))
            .unwrap_or(0.0);
        self.last_tick = Some(now);
        let env = Env {
            dt,
            motion: MotionSettings::from_app(cx),
            ..self.env(viewport, self.room)
        };
        self.modules.advance(&env, cx);

        let geometry = self.modules.geometry(&env);
        let (can_go_back, can_go_forward) = router_navigation(cx);
        LayoutContext::new(
            geometry.room,
            geometry.content_width,
            geometry.safe_insets,
            can_go_back,
            can_go_forward,
        )
        .with_app_width(geometry.app_width)
        .publish(cx);

        request_frame_if_needed(window, self.modules.pending());

        let updater = Updater::for_host(cx.weak_entity());
        let mut parts = self
            .modules
            .parts(&env, geometry.safe_insets, &updater, window, cx);
        let app: &mut App = cx;
        self.layout
            .compose(&mut parts, &mut ShellCx { window, app })
    }
}

impl<L: ShellLayout> ShellChrome for ShellHost<L> {
    fn id(&self) -> ShellId {
        self.id.clone()
    }

    fn title_bar_options(&self, _cx: &App) -> TitleBarOptions {
        self.modules.title_bar.options()
    }

    fn title_bar_content(&self, _cx: &App) -> TitleBarContent {
        self.modules.title_bar.title_content()
    }

    fn footing(&self, _window: &Window, _cx: &App) -> Footing {
        Footing::new(self.modules.footing_height(), gpui::px(0.0))
    }
}

impl<L: ShellLayout> ShellContent for ShellHost<L> {
    fn set_content(&mut self, view: AnyView, cx: &mut Context<Self>) {
        self.modules.set_content(view);
        cx.notify();
    }

    fn layout_context(&self, window: &Window, cx: &App) -> LayoutContext {
        let viewport = window.viewport_size();
        let room = if self.room_initialized {
            self.room
        } else {
            Room::from_width(viewport.width.as_f32(), &self.breakpoints)
        };
        let geometry = self.modules.geometry_settled(&self.env(viewport, room));
        let (can_go_back, can_go_forward) = router_navigation(cx);
        LayoutContext::new(
            geometry.room,
            geometry.content_width,
            geometry.safe_insets,
            can_go_back,
            can_go_forward,
        )
        .with_app_width(geometry.app_width)
    }
}

impl<L: ShellLayout> ShellResponsive for ShellHost<L> {
    fn set_breakpoints(&mut self, breakpoints: Breakpoints, _cx: &mut Context<Self>) {
        self.breakpoints = breakpoints;
    }
}

impl<L: ShellLayout> ShellRegions for ShellHost<L> {
    fn set_region_overrides(&mut self, overrides: RegionOverrides, cx: &mut Context<Self>) {
        self.modules.set_region_overrides(overrides, cx);
        cx.notify();
    }
}

impl<L: ShellLayout> ShellFooting for ShellHost<L> {
    fn set_footing_content(&mut self, content: BarContent, cx: &mut Context<Self>) {
        self.modules.set_footing_content(content, cx);
        cx.notify();
    }
}

impl<L: ShellLayout> Shell for ShellHost<L> {
    /// Every host declares every capability. A shell without the matching
    /// module ignores the call in [`Modules`], in one place.
    fn capabilities() -> ShellCapabilities<Self> {
        ShellCapabilities::none().responsive().regions().footing()
    }
}
