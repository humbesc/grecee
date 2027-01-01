//! Type-erased shell hosting used by the application root.

use crate::app::TitleBarContent;
use crate::io::Io;
use crate::layout::LayoutContext;
use crate::overlay::Overlays;
use crate::room::Breakpoints;
use crate::shell::{Footing, RegionOverrides, Shell, ShellCapabilities, ShellId, TitleBarOptions};
use crate::toast::ToastStack;
use gpui::{
    AnyView, App as GpuiApp, AppContext, Context, Entity, IntoElement, Render, Window, div,
};
use std::any::Any;

/// Placeholder screen used when a shell's content is cleared.
pub struct EmptyScreen;

impl Render for EmptyScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Type-erased shell operations used by [`Root`](crate::app::Root).
pub trait AnyShell: 'static {
    /// Stable shell identity.
    fn id(&self) -> ShellId;
    /// The shell's renderable view.
    fn view(&self) -> AnyView;
    /// Replaces the content region.
    fn set_content(&mut self, view: AnyView, cx: &mut GpuiApp);
    /// Clears the content region.
    fn clear_content(&mut self, cx: &mut GpuiApp);
    /// Applies responsive breakpoints.
    fn set_breakpoints(&mut self, breakpoints: Breakpoints, cx: &mut GpuiApp);
    /// Applies the active screen's region overrides, when the shell declares
    /// the regions capability.
    fn set_region_overrides(&mut self, overrides: RegionOverrides, cx: &mut GpuiApp);
    /// Applies the active screen's cached footing content, when the shell
    /// declares the footing capability.
    fn set_footing_content(&mut self, content: crate::bar::BarContent, cx: &mut GpuiApp);
    /// Chrome options for the window title bar.
    fn title_bar_options(&self, cx: &GpuiApp) -> TitleBarOptions;

    /// Content drawn inside the title bar.
    fn title_bar_content(&self, cx: &GpuiApp) -> TitleBarContent;
    /// Reserved band at the foot of the shell.
    fn footing(&self, window: &Window, cx: &GpuiApp) -> Footing;
    /// Current shell geometry and navigation state.
    fn layout_context(&self, window: &Window, cx: &GpuiApp) -> LayoutContext;
    /// Concrete shell entity for downcasting.
    fn as_any(&self) -> &dyn Any;
}

/// A typed shell entity stored in the root's shell map.
pub struct ShellHandle<S: Shell> {
    id: ShellId,
    entity: Entity<S>,
    capabilities: ShellCapabilities<S>,
}

impl<S: Shell> ShellHandle<S> {
    /// Wraps a shell entity with its registration id.
    pub fn new(id: ShellId, entity: Entity<S>) -> Self {
        Self {
            id,
            entity,
            capabilities: S::capabilities(),
        }
    }

    /// Returns the shell's entity.
    pub fn entity(&self) -> Entity<S> {
        self.entity.clone()
    }
}

impl<S: Shell> AnyShell for ShellHandle<S> {
    fn id(&self) -> ShellId {
        self.id.clone()
    }

    fn view(&self) -> AnyView {
        AnyView::from(self.entity.clone())
    }

    fn set_content(&mut self, view: AnyView, cx: &mut GpuiApp) {
        self.entity
            .update(cx, |shell, cx| shell.set_content(view, cx));
    }

    fn clear_content(&mut self, cx: &mut GpuiApp) {
        let empty = cx.new(|_| EmptyScreen);
        self.set_content(AnyView::from(empty), cx);
    }

    fn set_breakpoints(&mut self, breakpoints: Breakpoints, cx: &mut GpuiApp) {
        if let Some(hook) = self.capabilities.breakpoints {
            self.entity
                .update(cx, |shell, cx| hook(shell, breakpoints, cx));
        }
    }

    fn set_region_overrides(&mut self, overrides: RegionOverrides, cx: &mut GpuiApp) {
        if let Some(hook) = self.capabilities.regions {
            self.entity
                .update(cx, |shell, cx| hook(shell, overrides, cx));
        }
    }

    fn set_footing_content(&mut self, content: crate::bar::BarContent, cx: &mut GpuiApp) {
        if let Some(hook) = self.capabilities.footing {
            self.entity.update(cx, |shell, cx| hook(shell, content, cx));
        }
    }

    fn title_bar_options(&self, cx: &GpuiApp) -> TitleBarOptions {
        self.entity.read(cx).title_bar_options(cx)
    }

    fn title_bar_content(&self, cx: &GpuiApp) -> TitleBarContent {
        self.entity.read(cx).title_bar_content(cx)
    }

    fn footing(&self, window: &Window, cx: &GpuiApp) -> Footing {
        self.entity.read(cx).footing(window, cx)
    }

    fn layout_context(&self, window: &Window, cx: &GpuiApp) -> LayoutContext {
        self.entity.read(cx).layout_context(window, cx)
    }

    fn as_any(&self) -> &dyn Any {
        &self.entity
    }
}

/// Backwards-compatible name for the overlay manager.
pub type OverlayStack = Overlays;

/// Backwards-compatible name for the toast stack entity.
pub type ToastLayer = ToastStack;

/// Backwards-compatible name for the async bridge.
pub type IoHandle = Io;
