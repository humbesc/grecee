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
mod overrides;
mod panel;
mod region;
mod resizer;
mod workspace;

#[cfg(test)]
mod tests;

pub use fullscreen::FullscreenShell;
pub use identity::{Footing, ShellId, TitleBarOptions};
pub use overrides::RegionOverrides;
pub use panel::{Panel, PanelSpring};
pub use region::{BehaviorMap, Region, RegionBehavior, RegionEdge, RegionGeometry, ShellGeometry};
pub use resizer::{MIN_CONTENT_GUTTER, RegionResize, RegionResizer, clamp_inline_size};
pub use workspace::WorkspaceShell;

use crate::app::TitleBarContent;
use crate::layout::LayoutContext;
use crate::room::Breakpoints;
use crate::routing::{self, RouterHandle};
use gpui::{AnyView, App, Context, Render, Window};

/// A full-window layout that owns the active screen.
pub trait Shell: Render + 'static {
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

    fn title_bar_content(&self, _cx: &App) -> TitleBarContent {
        TitleBarContent::default()
    }

    /// Reserved band at the foot of the shell.
    fn footing(&self, window: &Window, cx: &App) -> Footing;

    /// Replaces the content region's view.
    fn set_content(&mut self, view: AnyView, cx: &mut Context<Self>);

    /// Current geometry and navigation state.
    fn layout_context(&self, window: &Window, cx: &App) -> LayoutContext;

    /// Applies the app-level breakpoint configuration.
    ///
    /// Shells that lay out responsive regions can override this. The default
    /// ignores the value.
    fn set_breakpoints(&mut self, breakpoints: Breakpoints, cx: &mut Context<Self>) {
        let _ = (breakpoints, cx);
    }

    /// Applies the active screen's region overrides.
    ///
    /// The default ignores them so custom shells and shells without regions
    /// stay source-compatible. [`WorkspaceShell`] uses them to replace or hide
    /// shell-level region defaults for the active screen.
    /// [`FullscreenShell`] has no regions and ignores overrides.
    fn set_region_overrides(&mut self, overrides: RegionOverrides, cx: &mut Context<Self>) {
        let _ = (overrides, cx);
    }

    /// Applies the active screen's cached Top/Bottom bar content.
    ///
    /// Shells with bars can override this. The default ignores it so custom
    /// shells and shells without bars stay source-compatible.
    fn set_bar_content(
        &mut self,
        top: crate::bar::BarContent,
        bottom: crate::bar::BarContent,
        cx: &mut Context<Self>,
    ) {
        let _ = (top, bottom, cx);
    }
}
fn router_navigation(cx: &App) -> (bool, bool) {
    if cx.try_global::<RouterHandle>().is_some() {
        (routing::can_go_back(cx), routing::can_go_forward(cx))
    } else {
        (false, false)
    }
}
