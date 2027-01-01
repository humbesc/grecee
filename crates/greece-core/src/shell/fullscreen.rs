//! The single-region fullscreen shell.

use crate::layout::LayoutContext;
use crate::room::{AppWidth, Breakpoints, Room};
use gpui::{AnyView, App, Context, Edges, IntoElement, ParentElement, Render, Styled, Window, div};

use super::{
    Footing, Shell, ShellCapabilities, ShellChrome, ShellContent, ShellId, ShellResponsive,
    TitleBarOptions, router_navigation,
};

/// A single full-window content region with no surrounding chrome.
///
/// The title bar is hidden, but minimize, maximize, and close controls remain
/// available at the top-right corner for both client and server decorations.
pub struct FullscreenShell {
    content: Option<AnyView>,
    breakpoints: Breakpoints,
}

impl Default for FullscreenShell {
    fn default() -> Self {
        Self::new()
    }
}

impl FullscreenShell {
    /// Creates an empty fullscreen shell.
    pub fn new() -> Self {
        Self {
            content: None,
            breakpoints: Breakpoints::default(),
        }
    }

    /// Sets the initial content view.
    pub fn content(mut self, content: impl Into<AnyView>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// Sets breakpoints used to classify the full-window content area.
    pub fn breakpoints(mut self, breakpoints: Breakpoints) -> Self {
        self.breakpoints = breakpoints;
        self
    }
}

impl Render for FullscreenShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let (can_go_back, can_go_forward) = router_navigation(cx);
        LayoutContext::new(
            Room::from_width(viewport.width.as_f32(), &self.breakpoints),
            viewport.width,
            Edges::default(),
            can_go_back,
            can_go_forward,
        )
        .with_app_width(AppWidth::from_width(
            viewport.width.as_f32(),
            &self.breakpoints,
        ))
        .publish(cx);

        let mut root = div().size_full();
        if let Some(content) = self.content.clone() {
            root = root.child(content);
        }
        root
    }
}

impl ShellChrome for FullscreenShell {
    fn id(&self) -> ShellId {
        ShellId::from_static("Fullscreen")
    }

    fn title_bar_options(&self, _cx: &App) -> TitleBarOptions {
        TitleBarOptions::controls_only()
    }

    fn footing(&self, _window: &Window, _cx: &App) -> Footing {
        Footing::zero()
    }
}

impl ShellContent for FullscreenShell {
    fn set_content(&mut self, view: AnyView, cx: &mut Context<Self>) {
        self.content = Some(view);
        cx.notify();
    }

    fn layout_context(&self, window: &Window, cx: &App) -> LayoutContext {
        let viewport = window.viewport_size();
        let (can_go_back, can_go_forward) = router_navigation(cx);
        LayoutContext::new(
            Room::from_width(viewport.width.as_f32(), &self.breakpoints),
            viewport.width,
            Edges::default(),
            can_go_back,
            can_go_forward,
        )
        .with_app_width(AppWidth::from_width(
            viewport.width.as_f32(),
            &self.breakpoints,
        ))
    }
}

impl ShellResponsive for FullscreenShell {
    fn set_breakpoints(&mut self, breakpoints: Breakpoints, _cx: &mut Context<Self>) {
        self.breakpoints = breakpoints;
    }
}

impl Shell for FullscreenShell {
    fn capabilities() -> ShellCapabilities<Self> {
        ShellCapabilities::none().responsive()
    }
}
