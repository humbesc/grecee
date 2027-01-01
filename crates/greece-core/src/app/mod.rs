//! Application builder, root entity, and screen lifecycle wiring.
//!
//! [`App`] collects registrations as plain values. [`App::run`] builds the
//! GPUI application, opens the single main window, installs the [`Root`]
//! entity, and enters the platform run loop. Tests and embedders can use
//! [`App::run_in`] to bootstrap into an existing [`gpui::App`].
mod actions;
mod config;
mod resize;
mod root;
mod shell;
#[cfg(test)]
mod tests;
mod title_bar;
pub use actions::{NavigateBack, NavigateForward, Reload, register_navigation_actions};
pub use config::{
    AppConfig, DEFAULT_MIN_SIZE, FtlDirLoader, clear_ftl_dir_loader, load_ftl_dir,
    set_ftl_dir_loader,
};
pub use root::{Root, RootHandle, destroy_screen};
pub use shell::{AnyShell, EmptyScreen, IoHandle, OverlayStack, ShellHandle, ToastLayer};
pub use title_bar::TitleBarContent;

use crate::app::config::DEFAULT_BOUNDS_SIZE;
use crate::io::Io;
use crate::layout;
use crate::nav::{self, NavRegistry};
use crate::overlay::{AnyOverlay, IntoDialog, Overlays};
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
        if cx.try_global::<AppBootstrapped>().is_some() {
            panic!("greece: App::run called more than once for the same GPUI app");
        }
        cx.set_global(AppBootstrapped);

        let App {
            bundle_id,
            title,
            min_size,
            initial,
            shells,
            routes,
            route_assertions,
            dialogs,
            stores,
            breakpoints,
            theme,
            ftl_dir,
            nav_bar,
        } = self;

        layout::init(cx);
        cx.set_global(AppConfig {
            ftl_dir: ftl_dir.clone(),
        });
        cx.set_global(NavRegistry::from_screen_regs(
            routes.iter().map(|registered| &registered.reg),
        ));
        if let Some(renderer) = nav::create_nav_bar_renderer() {
            cx.set_global(renderer);
        }

        if let Some(dir) = ftl_dir.as_deref() {
            if let Err(error) = load_ftl_dir(dir) {
                log::error!(
                    "greece: failed to load Fluent directory {}: {error}",
                    dir.display()
                );
            }
        }

        if let Some(theme) = theme {
            theme(cx);
        }

        let initial = initial.expect("greece: App requires an initial route");
        let initial_route = (initial.make)();
        let initial_key = AnyRoute::route_key(initial_route.as_ref());
        let router = cx.new(|_| Router::with_initial_boxed(initial_route));
        cx.set_global(RouterHandle::new(router.clone()));

        register_navigation_actions(cx);
        cx.bind_keys([
            gpui::KeyBinding::new("cmd-r", Reload, None),
            gpui::KeyBinding::new("ctrl-r", Reload, None),
        ]);

        // Stores must exist before screens, shells, and the root are built.
        // `init_stores` performs the topological sort and installs the
        // session-end hooks global.
        let _ = store::init_stores(cx, stores);
        let session_end = store::init_session(cx);

        let io = Io::new();
        cx.set_global(io.clone());
        let toasts = toast::init_toasts(cx);

        let mut shell_map: HashMap<ShellId, Box<dyn AnyShell>> = HashMap::new();
        let mut shell_order = Vec::new();
        for registration in shells {
            let (id, shell) = (registration.factory)(cx);
            if !shell_map.contains_key(&id) {
                shell_order.push(id.clone());
            }
            shell_map.insert(id, shell);
        }
        // Built-in shells are available unless the user registered the same id.
        // Append missing built-ins so user registrations keep their order.
        ensure_builtin_workspace(nav_bar, &mut shell_map, &mut shell_order, cx);
        ensure_builtin_shell::<FullscreenShell>(
            ShellId::from_static("Fullscreen"),
            &mut shell_map,
            &mut shell_order,
            cx,
        );
        for shell in shell_map.values_mut() {
            shell.set_breakpoints(breakpoints, cx);
        }

        let registered_keys: HashSet<RouteKey> =
            routes.iter().map(|registered| registered.reg.key).collect();
        for (_, assert) in &route_assertions {
            assert(&registered_keys);
        }

        let screen_types: HashMap<TypeId, RouteKey> = routes
            .iter()
            .filter_map(|registered| {
                registered
                    .screen_type
                    .map(|type_id| (type_id, registered.reg.key))
            })
            .collect();
        let screen_keys: Vec<RouteKey> =
            routes.iter().map(|registered| registered.reg.key).collect();
        let registrations: HashMap<RouteKey, RegisteredScreen> = routes
            .into_iter()
            .map(|registered| (registered.reg.key, registered))
            .collect();
        let dialog_views: Vec<Box<dyn AnyOverlay>> =
            dialogs.into_iter().map(|factory| factory(cx)).collect();

        let title = title.unwrap_or_else(|| SharedString::from("Greece"));
        let root = cx.new(|cx| {
            let mut root = Root {
                router: router.clone(),
                shells: shell_map,
                shell_order,
                active_shell: ShellId::DEFAULT,
                screens: screen_keys.into_iter().map(|key| (key, None)).collect(),
                lifecycle: HashMap::new(),
                region_overrides: HashMap::new(),
                screen_footings: HashMap::new(),
                registrations,
                screen_types,
                active_screen: None,
                dialogs: dialog_views,
                overlays: Overlays::default(),
                toasts,
                io: io.clone(),
                initial_route: initial,
                title: title.clone(),
                _subscriptions: Vec::new(),
            };
            let subscription = cx.subscribe(
                &router,
                |root: &mut Root, _, event: &NavigationEvent, cx: &mut Context<Root>| {
                    if *event == NavigationEvent::Moved {
                        let key = root.router.read(cx).current_key();
                        if let Some(key) = key {
                            root.transition_to(key, cx);
                        }
                    }
                },
            );
            root._subscriptions.push(subscription);

            let session_subscription = cx.subscribe(
                &session_end.entity(),
                |root: &mut Root, _, _: &store::SessionEndEvent, cx: &mut Context<Root>| {
                    root.session_ended(cx);
                },
            );
            root._subscriptions.push(session_subscription);

            let eager_keys: Vec<RouteKey> = root
                .registrations
                .values()
                .filter(|registered| registered.reg.eager)
                .map(|registered| registered.reg.key)
                .collect();
            for key in eager_keys {
                root.ensure_screen(key, cx);
            }
            root
        });
        cx.set_global(RootHandle::new(root.clone()));
        root.update(cx, |root, cx| root.transition_to(initial_key, cx));

        let min_size = min_size.unwrap_or(DEFAULT_MIN_SIZE);
        let title_bar = root.read(cx).title_bar_options(cx);
        let titlebar = if title_bar.hide || title_bar.controls_only {
            None
        } else {
            Some(gpui::TitlebarOptions {
                title: Some(title),
                appears_transparent: title_bar.integrated_controls,
                ..Default::default()
            })
        };
        let bounds = Bounds::centered(None, DEFAULT_BOUNDS_SIZE, cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar,
            app_id: Some(bundle_id),
            window_min_size: Some(min_size),
            ..Default::default()
        };
        cx.open_window(options, move |_, _| root)
            .detach_and_log_err(cx);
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

/// Adds the built-in workspace shell when no user registration owns its id.
fn ensure_builtin_workspace(
    nav_bar: bool,
    shells: &mut HashMap<ShellId, Box<dyn AnyShell>>,
    shell_order: &mut Vec<ShellId>,
    cx: &mut GpuiApp,
) {
    let id = ShellId::DEFAULT;
    if shells.contains_key(&id) {
        return;
    }
    let entity = cx.new(move |_| WorkspaceShell::new().nav_bar(nav_bar));
    shell_order.push(id.clone());
    shells.insert(id.clone(), Box::new(ShellHandle::new(id, entity)));
}

/// Adds a built-in shell when no user registration owns its id.
fn ensure_builtin_shell<S>(
    id: ShellId,
    shells: &mut HashMap<ShellId, Box<dyn AnyShell>>,
    shell_order: &mut Vec<ShellId>,
    cx: &mut GpuiApp,
) where
    S: Shell + Default + 'static,
{
    if shells.contains_key(&id) {
        return;
    }
    let entity = cx.new(|_| S::default());
    shell_order.push(id.clone());
    shells.insert(id.clone(), Box::new(ShellHandle::new(id, entity)));
}
