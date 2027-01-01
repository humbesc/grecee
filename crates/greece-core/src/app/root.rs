//! The window root entity, screen lifecycle, and shell composition.

use crate::app::resize::{client_resize_edges, client_resize_hit_area};
use crate::io::Io;
use crate::overlay::{AnyOverlay, Overlays};
use crate::routing::{self, AnyRoute, RouteKey, Router};
use crate::screen::ScreenLifecycle;
use crate::shell::{RegionOverrides, ShellId, TitleBarOptions};
use crate::store::{self};
use crate::toast::{self, ToastStack};
use gpui::{
    AnyView, App as GpuiApp, Context, Entity, EntityId, Global, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Subscription, Window, div, px,
};
use greece_ui::ThemeContextExt;
use std::any::TypeId;
use std::collections::HashMap;

use super::title_bar::{
    client_title_bar, client_title_bar_height, client_title_bar_visible, controls_only_overlay,
};
use super::{AnyShell, InitialRoute, RegisteredScreen};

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
/// `Root` owns the shell map, the lazily-created screens, and the router
/// subscription that drives screen transitions.
pub struct Root {
    pub(super) router: Entity<Router>,
    pub(super) shells: HashMap<ShellId, Box<dyn AnyShell>>,
    pub(super) shell_order: Vec<ShellId>,
    pub(super) active_shell: ShellId,
    pub(super) screens: HashMap<RouteKey, Option<AnyView>>,
    pub(super) lifecycle: HashMap<RouteKey, Box<dyn ScreenLifecycle>>,
    /// Region overrides cached when each screen is first created.
    pub(super) region_overrides: HashMap<RouteKey, RegionOverrides>,
    /// Footing content cached when each screen is first created.
    pub(super) screen_footings: HashMap<RouteKey, crate::bar::BarContent>,
    pub(super) registrations: HashMap<RouteKey, RegisteredScreen>,
    pub(super) screen_types: HashMap<TypeId, RouteKey>,
    pub(super) active_screen: Option<RouteKey>,
    pub(super) dialogs: Vec<Box<dyn AnyOverlay>>,
    pub(super) overlays: Overlays,
    pub(super) toasts: Entity<ToastStack>,
    pub(super) io: Io,
    pub(super) initial_route: InitialRoute,
    pub(super) title: SharedString,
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
        self.active_shell.clone()
    }

    /// True when `id` has a registered shell.
    pub fn has_shell(&self, id: &ShellId) -> bool {
        self.shells.contains_key(id)
    }

    /// The route key of the active screen.
    pub fn active_screen(&self) -> Option<RouteKey> {
        self.active_screen
    }

    /// The created view for `key`, or `None` while it is still lazy.
    pub fn screen_view(&self, key: RouteKey) -> Option<AnyView> {
        self.screens.get(&key).and_then(Clone::clone)
    }

    /// The typed screen entity for `key` when it exists.
    pub fn screen_entity<S: 'static>(&self, key: RouteKey) -> Option<Entity<S>> {
        self.screen_view(key)?.downcast::<S>().ok()
    }

    /// Returns the key registered for screen type `S`.
    pub fn key_for_screen<S: 'static>(&self) -> Option<RouteKey> {
        self.screen_types.get(&TypeId::of::<S>()).copied()
    }

    /// Returns the async bridge.
    pub fn io(&self) -> &Io {
        &self.io
    }

    /// Returns the toast stack entity.
    pub fn toasts(&self) -> Entity<ToastStack> {
        self.toasts.clone()
    }

    /// Whether a dialog entity was mounted during the last render pass.
    ///
    /// This includes the one-frame grace period after a dialog closes.
    pub fn is_dialog_mounted(&self, entity_id: EntityId) -> bool {
        self.overlays.is_mounted(entity_id)
    }

    /// Runs the session-end hooks declared by registered stores.
    pub(super) fn session_ended(&mut self, cx: &mut Context<Self>) {
        let hooks = cx.global::<store::SessionEndHooks>().clone();
        hooks.run(cx);
        cx.notify();
    }

    /// Re-runs the active screen's refresh hook unless it is loading.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.active_screen else {
            return;
        };
        let Some(lifecycle) = self.lifecycle.get_mut(&key) else {
            return;
        };
        if lifecycle.loading(cx) {
            return;
        }
        lifecycle.refresh(cx);
        cx.notify();
    }

    pub(super) fn title_bar_options(&self, cx: &GpuiApp) -> TitleBarOptions {
        self.shells
            .get(&self.active_shell)
            .map(|shell| shell.title_bar_options(cx))
            .unwrap_or_default()
    }

    fn target_shell(&self, key: RouteKey) -> ShellId {
        let requested = self
            .registrations
            .get(&key)
            .map(|registered| registered.reg.shell.clone())
            .unwrap_or_default();
        if self.shells.contains_key(&requested) {
            return requested;
        }
        if self.shells.contains_key(&ShellId::DEFAULT) {
            return ShellId::DEFAULT;
        }
        self.shell_order
            .first()
            .cloned()
            .unwrap_or_else(ShellId::default)
    }

    pub(super) fn ensure_screen(&mut self, key: RouteKey, cx: &mut Context<Self>) {
        if self
            .screens
            .get(&key)
            .is_some_and(|screen| screen.is_some())
        {
            return;
        }
        if !self.registrations.contains_key(&key) {
            panic!("greece: no screen registered for route key {key:?}");
        }

        let view = {
            let registration = &self.registrations[&key];
            (registration.reg.factory)(cx)
        };
        self.screen_types.entry(view.entity_type()).or_insert(key);
        let mut lifecycle = {
            let registration = &self.registrations[&key];
            registration
                .lifecycle
                .as_ref()
                .map(|factory| factory(view.clone()))
        };
        if let Some(lifecycle) = lifecycle.as_mut() {
            lifecycle.init(cx);
        }
        let region_overrides = lifecycle
            .as_mut()
            .map(|lifecycle| lifecycle.shell_regions(cx))
            .unwrap_or_default();
        let footing = lifecycle
            .as_mut()
            .map(|lifecycle| lifecycle.footing(cx))
            .unwrap_or_default();

        self.screens.insert(key, Some(view));
        if let Some(lifecycle) = lifecycle {
            self.lifecycle.insert(key, lifecycle);
        }
        self.region_overrides.insert(key, region_overrides);
        self.screen_footings.insert(key, footing);
    }

    pub(super) fn transition_to(&mut self, key: RouteKey, cx: &mut Context<Self>) {
        self.ensure_screen(key, cx);

        let target_shell = self.target_shell(key);
        let shell_changed = target_shell != self.active_shell;
        let screen_changed = self.active_screen != Some(key);

        if screen_changed {
            if let Some(previous) = self.active_screen {
                if let Some(lifecycle) = self.lifecycle.get_mut(&previous) {
                    lifecycle.set_inactive(cx);
                }
            }
        }

        if shell_changed {
            self.active_shell = target_shell.clone();
        }

        if screen_changed || shell_changed {
            if let Some(view) = self.screens.get(&key).and_then(Clone::clone) {
                if let Some(shell) = self.shells.get_mut(&target_shell) {
                    shell.set_content(view, cx);
                }
            }

            // Apply the arriving screen's cached overrides. Empty overrides
            // restore the shell defaults, so stale regions never survive a
            // transition between screens.
            let overrides = self.region_overrides.get(&key).cloned().unwrap_or_default();
            if let Some(shell) = self.shells.get_mut(&target_shell) {
                shell.set_region_overrides(overrides, cx);
            }
            let footing = self.screen_footings.get(&key).cloned().unwrap_or_default();
            if let Some(shell) = self.shells.get_mut(&target_shell) {
                shell.set_footing_content(footing, cx);
            }
        }

        if screen_changed {
            if let Some(lifecycle) = self.lifecycle.get_mut(&key) {
                lifecycle.set_active(cx);
            }
            self.active_screen = Some(key);
        }

        cx.notify();
    }

    fn remove_screen(&mut self, key: RouteKey, cx: &mut Context<Self>) {
        let was_active = self.active_screen == Some(key);
        self.screens.remove(&key);
        self.lifecycle.remove(&key);
        self.region_overrides.remove(&key);
        self.screen_footings.remove(&key);
        self.screen_types.retain(|_, registered| *registered != key);
        if was_active {
            self.active_screen = None;
            if let Some(shell) = self.shells.get_mut(&self.active_shell) {
                shell.clear_content(cx);
                shell.set_region_overrides(RegionOverrides::new(), cx);
            }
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
        let title_bar_options = self.title_bar_options(cx);
        let decorations = window.window_decorations();
        let show_client_title_bar = client_title_bar_visible(decorations, title_bar_options);

        let content_top = if show_client_title_bar {
            client_title_bar_height(title_bar_options)
        } else {
            px(0.0)
        };

        let mut root = div().relative().size_full().overflow_hidden();
        root = root.child(div().absolute().inset_0().bg(theme.background));

        let mut shell_host = div()
            .debug_selector(|| "greece-shell-host".to_string())
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .top(content_top);
        if let Some(shell) = self.shells.get(&self.active_shell) {
            shell_host = shell_host.child(shell.view());
        }
        root = root.child(shell_host);

        if show_client_title_bar {
            let platform_title = window.window_title();
            let title = if platform_title.is_empty() {
                self.title.clone()
            } else {
                SharedString::from(platform_title)
            };
            let custom_title_bar = self
                .shells
                .get(&self.active_shell)
                .map(|shell| shell.title_bar_content(cx))
                .unwrap_or_default();

            root = root.child(client_title_bar(
                title,
                custom_title_bar,
                title_bar_options,
                window.window_controls(),
                decorations,
                cx,
            ));
        }

        let mounted = {
            let dialogs = &self.dialogs;
            self.overlays
                .mount_all(dialogs.iter().map(|dialog| dialog.as_ref()), window, cx)
        };
        for dialog in mounted {
            root = root.child(div().absolute().inset_0().child(dialog));
        }

        let footing = self
            .shells
            .get(&self.active_shell)
            .map(|shell| shell.footing(window, cx))
            .unwrap_or_default();
        root = root.child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .justify_end()
                .items_end()
                .pb(toast::toast_bottom_offset(footing))
                .child(self.toasts.clone()),
        );

        for edge in client_resize_edges(decorations) {
            root = root.child(client_resize_hit_area(edge, decorations));
        }

        // Window controls sit above the resize handles so the top-right
        // corner handle never swallows clicks meant for them.
        if title_bar_options.controls_only
            || show_client_title_bar && !title_bar_options.integrated_controls
        {
            root = root.child(controls_only_overlay(
                title_bar_options,
                window.window_controls(),
                decorations,
                cx,
            ));
        }

        root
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

    let is_active = root.read(cx).active_screen == Some(key);
    if is_active {
        if !routing::back(cx) {
            let initial = root.read(cx).make_initial_route();
            routing::navigate_boxed(initial, cx);
        }
    }

    root.update(cx, |root, cx| root.remove_screen(key, cx));
    true
}
