//! Application builder, root entity, and screen lifecycle wiring.
//!
//! [`App`] collects registrations as plain values. [`App::run`] builds the
//! GPUI application, opens the single main window, installs the [`Root`]
//! entity, and enters the platform run loop. Tests and embedders can use
//! [`App::run_in`] to bootstrap into an existing [`gpui::App`].
mod actions;
mod bootstrap;
mod chrome;
mod config;
mod resize;
mod root;
mod screen_host;
mod shell;
mod shell_host;
#[cfg(test)]
mod tests;
mod title_bar;
pub use actions::{NavigateBack, NavigateForward, Reload, register_navigation_actions};
pub use config::{
    AppConfig, DEFAULT_MIN_SIZE, FtlDirLoader, clear_ftl_dir_loader, load_ftl_dir,
    set_ftl_dir_loader,
};
pub use root::{Root, RootHandle, destroy_screen};
pub use shell::{
    AnyShell, EmptyScreen, IoHandle, OverlayStack, ShellChrome, ShellContent, ShellHandle,
    ShellIdentity, ShellRegions, ToastLayer,
};
pub use title_bar::TitleBarContent;

use crate::app::chrome::ChromeLayer;
use crate::app::config::DEFAULT_BOUNDS_SIZE;
use crate::app::screen_host::ScreenHost;
use crate::app::shell_host::ShellHost;
use crate::io::Io;
use crate::layout;
use crate::nav::{self, NavRegistry};
use crate::overlay::{AnyOverlay, IntoDialog};
use crate::room::Breakpoints;
use crate::routing::{
    AnyRoute, NavigationEvent, Route, RouteKey, RouteRegistration, Router, RouterHandle,
};
use crate::screen::{Screen, ScreenHandle, ScreenLifecycle, ScreenReg};
use crate::shell::{FullscreenShell, Shell, ShellId, WorkspaceShell};
use crate::store::{self, Store, StoreDef};
use crate::toast::{self};
use gpui::{
    AnyView, App as GpuiApp, AppContext, Bounds, Context, Global, Pixels, SharedString, Size,
    TaskExt, WindowBounds, WindowOptions,
};
use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
/// Global marker preventing a second bootstrap in the same GPUI app.
struct AppBootstrapped;

impl Global for AppBootstrapped {}
type LifecycleFactory = Box<dyn Fn(AnyView) -> Box<dyn ScreenLifecycle>>;

struct RegisteredScreen {
    reg: ScreenReg,
    lifecycle: Option<LifecycleFactory>,
    screen_type: Option<TypeId>,
}

struct ShellRegistration {
    factory: Box<dyn FnOnce(&mut GpuiApp) -> (ShellId, Box<dyn AnyShell>)>,
}

struct InitialRoute {
    make: Box<dyn Fn() -> Box<dyn AnyRoute>>,
}

/// Builder for a Greece application.
///
/// Registrations are stored until [`App::run`] (or [`App::run_in`] in tests)
/// turns them into GPUI entities.
pub struct App {
    bundle_id: String,
    title: Option<SharedString>,
    min_size: Option<Size<Pixels>>,
    initial: Option<InitialRoute>,
    shells: Vec<ShellRegistration>,
    routes: Vec<RegisteredScreen>,
    route_assertions: Vec<(TypeId, fn(&HashSet<RouteKey>))>,
    dialogs: Vec<Box<dyn Fn(&mut GpuiApp) -> Box<dyn AnyOverlay>>>,
    stores: Vec<StoreDef>,
    breakpoints: Breakpoints,
    theme: Option<Box<dyn FnOnce(&mut GpuiApp)>>,
    ftl_dir: Option<PathBuf>,
    nav_bar: bool,
    storages: HashMap<String, Arc<dyn crate::persistence::Storage>>,
    state_dir: Option<PathBuf>,
    secrets: Option<Arc<dyn crate::persistence::SecretStore>>,
}

impl App {
    /// Creates an application builder for `bundle_id`.
    pub fn new(bundle_id: impl Into<String>) -> Self {
        Self {
            bundle_id: bundle_id.into(),
            title: None,
            min_size: None,
            initial: None,
            shells: Vec::new(),
            routes: Vec::new(),
            route_assertions: Vec::new(),
            dialogs: Vec::new(),
            stores: Vec::new(),
            breakpoints: Breakpoints::default(),
            theme: None,
            ftl_dir: None,
            nav_bar: true,
            storages: HashMap::new(),
            state_dir: None,
            secrets: None,
        }
    }

    /// Sets the window title.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the window minimum size in logical pixels.
    ///
    /// Defaults to 480 x 400.
    pub fn min_size(mut self, min_size: Size<Pixels>) -> Self {
        self.min_size = Some(min_size);
        self
    }

    /// Sets the route the application boots at.
    pub fn initial<R>(mut self, route: R) -> Self
    where
        R: Route + AnyRoute + RouteRegistration,
    {
        self.register_route_assertion::<R>();
        self.initial = Some(InitialRoute {
            make: Box::new(move || Box::new(route.clone())),
        });
        self
    }

    /// Registers a shell, replacing any earlier registration with the same id.
    ///
    /// The shell's [`Shell::id`] determines which `#[route(shell = "...")]`
    /// activates it. Built-in shells provide their own ids. [`WorkspaceShell`]
    /// (`Workspace`) and [`FullscreenShell`] (`Fullscreen`) are registered
    /// automatically, so this method is only needed to customize or replace a
    /// built-in shell or to add a custom one.
    pub fn shell<S: Shell>(self, shell: S) -> Self {
        self.shell_with(move |_| shell)
    }

    /// Alias for [`App::shell`].
    #[deprecated(note = "use `shell`")]
    pub fn register_shell<S: Shell>(self, shell: S) -> Self {
        self.shell(shell)
    }

    /// Registers a shell created by a factory during startup.
    ///
    /// The factory runs inside [`App::run_in`] after the router and registered
    /// stores have been initialized, and before the window opens. Use it to
    /// create GPUI entities for panels, subscribe them to router or store
    /// changes, and build the shell without calling `gpui_platform` directly.
    ///
    /// Built-in shells are registered automatically. Use this to customize or
    /// replace one, for example by building a [`WorkspaceShell`] with panels.
    ///
    /// For a shell that is already a plain value, use [`App::shell`].
    pub fn shell_with<S, F>(mut self, factory: F) -> Self
    where
        S: Shell,
        F: FnOnce(&mut GpuiApp) -> S + 'static,
    {
        self.shells.push(ShellRegistration {
            factory: Box::new(move |cx| {
                let shell = factory(cx);
                let entity = cx.new(|_| shell);
                let id = entity.read(cx).id();
                let handle = ShellHandle::new(id.clone(), entity);
                (id, Box::new(handle) as Box<dyn AnyShell>)
            }),
        });
        self
    }

    /// Alias for [`App::shell_with`].
    #[deprecated(note = "use `shell_with`")]
    pub fn register_shell_with<S, F>(self, factory: F) -> Self
    where
        S: Shell,
        F: FnOnce(&mut GpuiApp) -> S + 'static,
    {
        self.shell_with(factory)
    }

    /// Registers a shell under an explicit id.
    ///
    /// Registering under a built-in id (`Workspace` or `Fullscreen`) replaces
    /// that built-in shell. Other built-ins are still added automatically.
    pub fn shell_named<S: Shell>(self, id: impl Into<ShellId>, shell: S) -> Self {
        self.shell_named_with(id, move |_| shell)
    }

    /// Alias for [`App::shell_named`].
    #[deprecated(note = "use `shell_named`")]
    pub fn register_shell_named<S: Shell>(self, id: impl Into<ShellId>, shell: S) -> Self {
        self.shell_named(id, shell)
    }

    /// Registers a factory-created shell under an explicit id.
    ///
    /// This is the explicit-id form of [`App::shell_with`]. The factory runs
    /// after router and store globals exist, before the window opens.
    /// Registering under a built-in id (`Workspace` or `Fullscreen`) replaces
    /// that built-in shell.
    pub fn shell_named_with<S, F>(mut self, id: impl Into<ShellId>, factory: F) -> Self
    where
        S: Shell,
        F: FnOnce(&mut GpuiApp) -> S + 'static,
    {
        let id = id.into();
        self.shells.push(ShellRegistration {
            factory: Box::new(move |cx| {
                let shell = factory(cx);
                let entity = cx.new(|_| shell);
                let handle = ShellHandle::new(id.clone(), entity);
                (id, Box::new(handle) as Box<dyn AnyShell>)
            }),
        });
        self
    }

    /// Alias for [`App::shell_named_with`].
    #[deprecated(note = "use `shell_named_with`")]
    pub fn register_shell_named_with<S, F>(self, id: impl Into<ShellId>, factory: F) -> Self
    where
        S: Shell,
        F: FnOnce(&mut GpuiApp) -> S + 'static,
    {
        self.shell_named_with(id, factory)
    }

    /// Registers a screen from `#[derive(Screen)]`.
    ///
    /// The registration carries the route key, shell, and lazy/eager policy.
    /// Use [`App::route_with`] when the root should also call the screen's
    /// typed [`Screen`] lifecycle methods.
    pub fn route(mut self, reg: ScreenReg) -> Self {
        self.routes.push(RegisteredScreen {
            reg,
            lifecycle: None,
            screen_type: None,
        });
        self
    }

    /// Registers a screen together with its typed lifecycle implementation.
    ///
    /// `reg` normally comes from `ScreenType::screen_reg()` generated by
    /// `#[derive(Screen)]`; the type parameter supplies the lifecycle bridge.
    pub fn route_with<S>(mut self, reg: ScreenReg) -> Self
    where
        S: Screen,
        S::Route: RouteRegistration,
    {
        self.register_route_assertion::<S::Route>();
        let lifecycle: LifecycleFactory = Box::new(|view: AnyView| {
            let entity = view.clone().downcast::<S>().unwrap_or_else(|_| {
                panic!(
                    "greece: screen factory for `{}` returned a different entity type",
                    std::any::type_name::<S>()
                )
            });
            Box::new(ScreenHandle::<S>::new(entity, view))
        });
        self.routes.push(RegisteredScreen {
            reg,
            lifecycle: Some(lifecycle),
            screen_type: Some(TypeId::of::<S>()),
        });
        self
    }

    /// Registers a route enum for the startup registration assertion.
    ///
    /// This is only necessary when the enum is not the type passed to
    /// [`App::initial`] or [`App::route_with`].
    pub fn route_type<R>(mut self) -> Self
    where
        R: Route + RouteRegistration,
    {
        self.register_route_assertion::<R>();
        self
    }

    /// Registers a dialog factory.
    ///
    /// The factory returns a typed dialog entity implementing
    /// [`Overlay`](crate::overlay::Overlay). Dialogs are instantiated once at
    /// startup and mounted each frame while their `open` method returns true.
    /// Plain `AnyView` values are accepted as always-on dialogs for
    /// compatibility with simple overlays.
    pub fn dialog<D>(mut self, factory: impl Fn(&mut GpuiApp) -> D + 'static) -> Self
    where
        D: IntoDialog + 'static,
    {
        self.dialogs
            .push(Box::new(move |cx| factory(cx).into_dialog()));
        self
    }

    /// Registers a store.
    pub fn store<S: Store>(mut self) -> Self {
        self.stores.push(S::store_def());
        self
    }

    /// Registers a store that is loaded and saved by the persistence engine.
    pub fn persisted<S>(mut self) -> Self
    where
        S: Store + crate::persistence::Persist,
    {
        let mut def = S::store_def();
        def.persist = Some(crate::persistence::PersistDef::of::<S>(S::STORAGE));
        self.stores.push(def);
        self
    }

    /// Registers a named persistence storage backend.
    pub fn storage(
        mut self,
        name: impl Into<String>,
        storage: impl crate::persistence::Storage,
    ) -> Self {
        self.storages.insert(name.into(), Arc::new(storage));
        self
    }

    /// Replaces the secret store (default: the OS keyring when the `keyring` feature is on).
    pub fn secrets(mut self, store: impl crate::persistence::SecretStore) -> Self {
        self.secrets = Some(Arc::new(store));
        self
    }

    /// Overrides the default file persistence directory.
    pub fn state_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.state_dir = Some(dir.into());
        self
    }

    /// Sets the responsive breakpoints used by shells.
    pub fn breakpoints(mut self, breakpoints: Breakpoints) -> Self {
        self.breakpoints = breakpoints;
        self
    }

    /// Enables or disables the default Workspace nav bar.
    ///
    /// A user-provided Left region always overrides the nav bar, even when
    /// this remains enabled.
    pub fn nav_bar(mut self, nav_bar: bool) -> Self {
        self.nav_bar = nav_bar;
        self
    }

    /// Registers a theme initializer.
    ///
    /// The closure runs once during startup, before screens are created. It can
    /// install theme globals or apply runtime theme values.
    pub fn theme(mut self, theme: impl FnOnce(&mut GpuiApp) + 'static) -> Self {
        self.theme = Some(Box::new(theme));
        self
    }

    /// Sets the directory containing the application's Fluent resources.
    pub fn ftl_dir(mut self, path: impl Into<PathBuf>) -> Self {
        self.ftl_dir = Some(path.into());
        self
    }

    /// Builds the GPUI application, opens one window, and runs the event loop.
    pub fn run(self) {
        self.run_with(gpui_platform::application());
    }

    /// Runs the application on a caller-provided GPUI application.
    pub fn run_with(self, application: gpui::Application) {
        application.run(move |cx| self.run_in(cx));
    }

    /// Bootstraps the application into an existing GPUI context.
    ///
    /// This is the testable core of [`App::run`]. It installs globals, creates
    /// the root and shell entities, opens exactly one window, and returns
    /// without entering a run loop. [`WorkspaceShell`] and [`FullscreenShell`]
    /// are registered automatically unless a shell already owns their ids.
    pub fn run_in(self, cx: &mut GpuiApp) {
        bootstrap::run(self, cx);
    }

    fn register_route_assertion<R>(&mut self)
    where
        R: Route + RouteRegistration,
    {
        let type_id = TypeId::of::<R>();
        if self
            .route_assertions
            .iter()
            .any(|(registered, _)| *registered == type_id)
        {
            return;
        }
        self.route_assertions.push((type_id, assert_routes::<R>));
    }
}

fn assert_routes<R>(registered: &HashSet<RouteKey>)
where
    R: RouteRegistration,
{
    R::assert_registered(|key| registered.contains(&key));
}
