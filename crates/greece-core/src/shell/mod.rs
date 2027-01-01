//! Shells, regions, and responsive panel layout.
//!
//! A [`Shell`] is the full-window layout for the active screen. Built-in
//! shells are [`WorkspaceShell`] (panels around a content area) and
//! [`FullscreenShell`] (a single content region). [`App::run_in`](crate::app::App::run_in)
//! registers both automatically; an application registers a shell under the
//! same id only to customize or replace a built-in. Every shell publishes a
//! [`LayoutContext`] each frame so screens can read the content-area geometry
//! without knowing which shell is active.

mod fullscreen;
mod identity;
pub mod kit;
mod overrides;
mod panel;
mod region;
mod resizer;
mod workspace;

#[cfg(test)]
mod tests;

pub use fullscreen::{FullscreenLayout, FullscreenShell};
pub use identity::{Footing, ShellId, TitleBarOptions};
pub use overrides::RegionOverrides;
pub use panel::{Panel, PanelSpring};
pub use region::{BehaviorMap, Region, RegionBehavior, RegionEdge, RegionGeometry, ShellGeometry};
pub use resizer::{
    MIN_CONTENT_GUTTER, RegionResize, RegionResizer, ResizeHandleStyle, clamp_inline_size,
};
pub use workspace::WorkspaceShell;

use crate::app::TitleBarContent;
use crate::layout::LayoutContext;
use crate::room::Breakpoints;
use crate::routing::{self, RouterHandle};
use gpui::{AnyView, App, Context, Render, Window};

/// Window chrome a shell draws: identity, title bar and the reserved footing band.
pub trait ShellChrome: Render + 'static {
    /// Stable identity used by screen registrations.
    ///
    /// Built-in shells override this. Custom shells that are registered under
    /// a `#[route(shell = "...")]` name should override it as well, or use
    /// `App::shell_named`.
    fn id(&self) -> ShellId {
        ShellId::DEFAULT
    }

    /// Chrome options drawn above this shell.
    fn title_bar_options(&self, cx: &App) -> TitleBarOptions;

    /// Content drawn inside the title bar.
    fn title_bar_content(&self, _cx: &App) -> TitleBarContent {
        TitleBarContent::default()
    }

    /// Reserved band at the foot of the shell.
    fn footing(&self, window: &Window, cx: &App) -> Footing;
}

/// The content area a shell hosts and the geometry it publishes.
pub trait ShellContent: Render + 'static {
    /// Replaces the content region's view.
    fn set_content(&mut self, view: AnyView, cx: &mut Context<Self>);

    /// Current geometry and navigation state.
    fn layout_context(&self, window: &Window, cx: &App) -> LayoutContext;
}

/// Capability: the shell lays out responsive regions from [`Breakpoints`].
pub trait ShellResponsive: Render + 'static {
    /// Applies the app-level breakpoint configuration.
    fn set_breakpoints(&mut self, breakpoints: Breakpoints, cx: &mut Context<Self>);
}

/// Capability: the shell has regions the active screen can override.
///
/// [`WorkspaceShell`] uses this to replace or hide shell-level region
/// defaults for the active screen.
pub trait ShellRegions: Render + 'static {
    /// Applies the active screen's region overrides.
    fn set_region_overrides(&mut self, overrides: RegionOverrides, cx: &mut Context<Self>);
}

/// Capability: the shell has a footing row the active screen can fill.
pub trait ShellFooting: Render + 'static {
    /// Applies the active screen's cached footing content.
    fn set_footing_content(&mut self, content: crate::bar::BarContent, cx: &mut Context<Self>);
}

type Hook<S, T> = fn(&mut S, T, &mut Context<S>);

/// The optional capabilities a shell opts into.
///
/// Build it in [`Shell::capabilities`]. A capability that is not declared is
/// skipped by the framework, in one place, instead of by a no-op default in
/// every method.
pub struct ShellCapabilities<S> {
    pub(crate) breakpoints: Option<Hook<S, Breakpoints>>,
    pub(crate) regions: Option<Hook<S, RegionOverrides>>,
    pub(crate) footing: Option<Hook<S, crate::bar::BarContent>>,
}

impl<S> ShellCapabilities<S> {
    /// No optional capability.
    pub const fn none() -> Self {
        Self {
            breakpoints: None,
            regions: None,
            footing: None,
        }
    }
}

impl<S: ShellResponsive> ShellCapabilities<S> {
    /// Declares [`ShellResponsive`].
    pub fn responsive(mut self) -> Self {
        self.breakpoints = Some(S::set_breakpoints);
        self
    }
}

impl<S: ShellRegions> ShellCapabilities<S> {
    /// Declares [`ShellRegions`].
    pub fn regions(mut self) -> Self {
        self.regions = Some(S::set_region_overrides);
        self
    }
}

impl<S: ShellFooting> ShellCapabilities<S> {
    /// Declares [`ShellFooting`].
    pub fn footing(mut self) -> Self {
        self.footing = Some(S::set_footing_content);
        self
    }
}

/// A full-window layout that owns the active screen.
///
/// A shell implements [`ShellChrome`] and [`ShellContent`], plus any of
/// [`ShellResponsive`], [`ShellRegions`] and [`ShellFooting`] it supports, and
/// lists those in [`Shell::capabilities`].
pub trait Shell: ShellChrome + ShellContent {
    /// The optional capabilities this shell supports. None by default.
    fn capabilities() -> ShellCapabilities<Self>
    where
        Self: Sized,
    {
        ShellCapabilities::none()
    }
}

fn router_navigation(cx: &App) -> (bool, bool) {
    if cx.try_global::<RouterHandle>().is_some() {
        (routing::can_go_back(cx), routing::can_go_forward(cx))
    } else {
        (false, false)
    }
}
