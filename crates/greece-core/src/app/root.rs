//! The window root entity, screen lifecycle, and shell composition.

use crate::io::Io;
use crate::routing::{self, AnyRoute, RouteKey, Router};
use crate::shell::{ShellId, TitleBarOptions};
use crate::store::{self};
use crate::toast::ToastStack;
use gpui::{
    AnyView, App as GpuiApp, Context, Entity, EntityId, Global, IntoElement, ParentElement, Render,
    Styled, Subscription, Window, div,
};
use greece_ui::ThemeContextExt;

use super::InitialRoute;
use super::chrome::ChromeLayer;
use super::screen_host::ScreenHost;
use super::shell_host::ShellHost;

/// Global handle to the application's [`Root`] entity.
#[derive(Clone)]
pub struct RootHandle {
    root: Entity<Root>,
}

impl RootHandle {
    /// Wraps a root entity.
    pub fn new(root: Entity<Root>) -> Self {
        Self { root }
    }

    /// Returns a clone of the root entity.
    pub fn entity(&self) -> Entity<Root> {
        self.root.clone()
    }
}

impl Global for RootHandle {}

/// The single render root owned by the application window.
///
/// `Root` composes a [`ScreenHost`], a [`ShellHost`] and a [`ChromeLayer`],
/// and owns the router subscription that drives screen transitions.
pub struct Root {
    pub(super) router: Entity<Router>,
    pub(super) shells: ShellHost,
    pub(super) screens: ScreenHost,
    pub(super) chrome: ChromeLayer,
    pub(super) io: Io,
    pub(super) initial_route: InitialRoute,
    pub(super) _subscriptions: Vec<Subscription>,
}

impl Root {
    /// Returns the root entity registered for `cx`.
    pub fn global(cx: &GpuiApp) -> Entity<Self> {
        cx.global::<RootHandle>().entity()
    }

    /// Returns the root entity if the app has been bootstrapped.
    pub fn try_global(cx: &GpuiApp) -> Option<Entity<Self>> {
        cx.try_global::<RootHandle>().map(RootHandle::entity)
    }

    /// The currently active shell id.
    pub fn active_shell(&self) -> ShellId {
        self.shells.active.clone()
    }

    /// True when `id` has a registered shell.
    pub fn has_shell(&self, id: &ShellId) -> bool {
        self.shells.has(id)
    }

    /// The route key of the active screen.
    pub fn active_screen(&self) -> Option<RouteKey> {
        self.screens.active
    }

    /// The created view for `key`, or `None` while it is still lazy.
    pub fn screen_view(&self, key: RouteKey) -> Option<AnyView> {
        self.screens.view(key)
    }

    /// The typed screen entity for `key` when it exists.
    pub fn screen_entity<S: 'static>(&self, key: RouteKey) -> Option<Entity<S>> {
        self.screen_view(key)?.downcast::<S>().ok()
    }

    /// Returns the key registered for screen type `S`.
    pub fn key_for_screen<S: 'static>(&self) -> Option<RouteKey> {
        self.screens.key_for::<S>()
    }

    /// Returns the async bridge.
    pub fn io(&self) -> &Io {
        &self.io
    }

    /// Returns the toast stack entity.
    pub fn toasts(&self) -> Entity<ToastStack> {
        self.chrome.toasts.clone()
    }

    /// Whether a dialog entity was mounted during the last render pass.
    ///
    /// This includes the one-frame grace period after a dialog closes.
    pub fn is_dialog_mounted(&self, entity_id: EntityId) -> bool {
        self.chrome.is_dialog_mounted(entity_id)
    }

    /// Runs the session-end hooks declared by registered stores.
    pub(super) fn session_ended(&mut self, cx: &mut Context<Self>) {
        let hooks = cx.global::<store::SessionEndHooks>().clone();
        hooks.run(cx);
        crate::persistence::save_all(cx);
        cx.notify();
    }

    /// Re-runs the active screen's refresh hook unless it is loading.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if self.screens.reload_active(cx) {
            cx.notify();
        }
    }

    pub(super) fn title_bar_options(&self, cx: &GpuiApp) -> TitleBarOptions {
        self.shells.title_bar_options(cx)
    }

    pub(super) fn ensure_screen(&mut self, key: RouteKey, cx: &mut Context<Self>) {
        self.screens.ensure(key, cx);
    }

    pub(super) fn transition_to(&mut self, key: RouteKey, cx: &mut Context<Self>) {
        self.screens.ensure(key, cx);

        let target_shell = self.shells.target_for(self.screens.requested_shell(key));
        let shell_changed = target_shell != self.shells.active;
        let screen_changed = self.screens.active != Some(key);

        if screen_changed {
            if let Some(previous) = self.screens.active {
                self.screens.deactivate(previous, cx);
            }
        }

        if screen_changed || shell_changed {
            let arrival = self.screens.arrival(key);
            self.shells.show(target_shell, arrival, cx);
        }

        if screen_changed {
            self.screens.activate(key, cx);
        }

        cx.notify();
    }

    fn remove_screen(&mut self, key: RouteKey, cx: &mut Context<Self>) {
        if self.screens.remove(key) {
            self.shells.clear_active(cx);
        }
        cx.notify();
    }

    fn make_initial_route(&self) -> Box<dyn AnyRoute> {
        (self.initial_route.make)()
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let options = self.title_bar_options(cx);
        let content_top = self.chrome.content_top(window, options);

        let root = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .child(div().absolute().inset_0().bg(theme.background))
            .child(self.shells.host_element(content_top));
        self.chrome.layer(root, &self.shells, options, window, cx)
    }
}

/// Destroys a registered screen and removes it from the root.
///
/// If the screen is active, the router moves back first. When there is no back
/// history, navigation falls back to the app's initial route. A subsequent
/// navigation to the destroyed route creates the screen again.
///
/// Returns `false` when no matching screen type was registered.
pub fn destroy_screen<S: 'static>(cx: &mut GpuiApp) -> bool {
    let Some(root) = Root::try_global(cx) else {
        return false;
    };
    let Some(key) = root.read(cx).key_for_screen::<S>() else {
        return false;
    };

    let is_active = root.read(cx).active_screen() == Some(key);
    if is_active {
        if !routing::back(cx) {
            let initial = root.read(cx).make_initial_route();
            routing::navigate_boxed(initial, cx);
        }
    }

    root.update(cx, |root, cx| root.remove_screen(key, cx));
    true
}
