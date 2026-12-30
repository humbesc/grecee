//! Application builder, root entity, and screen lifecycle wiring.
//!
//! [`App`] collects registrations as plain values. [`App::run`] builds the
//! GPUI application, opens the single main window, installs the [`Root`]
//! entity, and enters the platform run loop. Tests and embedders can use
//! [`App::run_in`] to bootstrap into an existing [`gpui::App`].

use crate::io::Io;
use crate::layout::{self, LayoutContext};
use crate::overlay::{AnyOverlay, IntoDialog, Overlays};
use crate::room::Breakpoints;
use crate::routing::{
    self, AnyRoute, NavigationEvent, Route, RouteKey, RouteRegistration, Router, RouterHandle,
};
use crate::screen::{Screen, ScreenHandle, ScreenLifecycle, ScreenReg};
use crate::shell::{Footing, Shell, ShellId, TitleBarOptions, WorkspaceShell};
use crate::store::{self, Store, StoreDef};
use crate::toast::{self, ToastStack};
use gpui::{
    AnyView, App as GpuiApp, AppContext, Bounds, Context, Entity, EntityId, Global, IntoElement,
    ParentElement, Pixels, Render, SharedString, Size, Styled, Subscription, TaskExt, Window,
    WindowBounds, WindowOptions, actions, div, px, rgb, size,
};
use std::any::{Any, TypeId};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

actions!(gpui, [NavigateBack, NavigateForward]);
actions!(greece, [Reload]);

/// The default window minimum size in logical pixels.
pub const DEFAULT_MIN_SIZE: Size<Pixels> = size(px(480.0), px(400.0));

/// Registers the standard GPUI navigation actions on `cx`.
///
/// `NavigateBack` and `NavigateForward` drive the global [`routing::Router`].
/// `Reload` calls [`Screen::refresh`] on the active screen unless it is loading.
pub fn register_navigation_actions(cx: &mut GpuiApp) {
    cx.on_action(|_: &NavigateBack, cx| {
        routing::back(cx);
    })
    .on_action(|_: &NavigateForward, cx| {
        routing::forward(cx);
    })
    .on_action(|_: &Reload, cx| {
        if let Some(root) = Root::try_global(cx) {
            root.update(cx, |root, cx| root.reload(cx));
        }
    });
}

/// Global marker preventing a second bootstrap in the same GPUI app.
struct AppBootstrapped;

impl Global for AppBootstrapped {}

/// Application-level paths and settings exposed for later wiring.
#[derive(Clone, Debug, Default)]
pub struct AppConfig {
    /// Directory containing the application's Fluent resources.
    pub ftl_dir: Option<PathBuf>,
}

impl Global for AppConfig {}

/// Loads an application's Fluent resources into the process-wide resolver.
///
/// `greece-core` owns the [`App::ftl_dir`] builder value but must not depend on
/// `greece-ui`. The facade registers a loader that forwards to
/// `greece_ui::i18n::register_ftl_dir`; embedders can register their own
/// callback instead. This keeps the dependency direction one-way while making
/// application and framework strings share one resolver.
pub type FtlDirLoader = dyn Fn(&Path) -> Result<(), String> + Send + Sync + 'static;

static FTL_DIR_LOADER: RwLock<Option<Arc<FtlDirLoader>>> = RwLock::new(None);

/// Installs the process-wide Fluent directory loader.
///
/// The loader is called by [`App::run_in`] when [`App::ftl_dir`] was set. Only
/// one loader is active at a time; installing a new one replaces the previous
/// value.
pub fn set_ftl_dir_loader(loader: impl Fn(&Path) -> Result<(), String> + Send + Sync + 'static) {
    let mut slot = FTL_DIR_LOADER
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *slot = Some(Arc::new(loader));
}

/// Removes the process-wide Fluent directory loader.
pub fn clear_ftl_dir_loader() {
    let mut slot = FTL_DIR_LOADER
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *slot = None;
}

/// Runs the registered Fluent directory loader for `path`.
///
/// Returns an error when no loader is installed or the loader rejects the
/// directory. The caller decides whether that is fatal.
pub fn load_ftl_dir(path: &Path) -> Result<(), String> {
    let loader = FTL_DIR_LOADER
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    match loader {
        Some(loader) => loader(path),
        None => Err(format!(
            "greece: no Fluent loader registered for {}; use greece::App or call \
             greece::install() before running",
            path.display()
        )),
    }
}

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

    /// Registers a shell.
    ///
    /// The shell's [`Shell::id`] determines which `#[route(shell = "...")]`
    /// activates it. Built-in shells provide their own ids.
    pub fn shell<S: Shell>(mut self, shell: S) -> Self {
        self.shells.push(ShellRegistration {
            factory: Box::new(move |cx| {
                let entity = cx.new(|_| shell);
                let id = entity.read(cx).id();
                let handle = ShellHandle::new(id.clone(), entity);
                (id, Box::new(handle) as Box<dyn AnyShell>)
            }),
        });
        self
    }

    /// Registers a shell under an explicit id.
    pub fn shell_named<S: Shell>(mut self, id: impl Into<ShellId>, shell: S) -> Self {
        let id = id.into();
        self.shells.push(ShellRegistration {
            factory: Box::new(move |cx| {
                let entity = cx.new(|_| shell);
                let handle = ShellHandle::new(id.clone(), entity);
                (id, Box::new(handle) as Box<dyn AnyShell>)
            }),
        });
        self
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
    /// without entering a run loop.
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
        } = self;

        layout::init(cx);
        cx.set_global(AppConfig {
            ftl_dir: ftl_dir.clone(),
        });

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
            shell_order.push(id.clone());
            shell_map.insert(id, shell);
        }
        if shell_map.is_empty() {
            let entity = cx.new(|_| WorkspaceShell::new());
            let id = entity.read(cx).id();
            shell_order.push(id.clone());
            shell_map.insert(id.clone(), Box::new(ShellHandle::new(id, entity)));
        }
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

        let root = cx.new(|cx| {
            let mut root = Root {
                router: router.clone(),
                shells: shell_map,
                shell_order,
                active_shell: ShellId::DEFAULT,
                screens: screen_keys.into_iter().map(|key| (key, None)).collect(),
                lifecycle: HashMap::new(),
                registrations,
                screen_types,
                active_screen: None,
                dialogs: dialog_views,
                overlays: Overlays::default(),
                toasts,
                io: io.clone(),
                initial_route: initial,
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
        let title = title.unwrap_or_else(|| SharedString::from("Greece"));
        let title_bar = root.read(cx).title_bar_options(cx);
        let titlebar = if title_bar.hide {
            None
        } else {
            Some(gpui::TitlebarOptions {
                title: Some(title),
                appears_transparent: title_bar.integrated_controls,
                ..Default::default()
            })
        };
        let bounds = Bounds::centered(None, size(px(960.0), px(640.0)), cx);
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

/// Placeholder screen used when a shell's content is cleared.
pub struct EmptyScreen;

impl Render for EmptyScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Type-erased shell operations used by [`Root`].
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
    /// Chrome options for the window title bar.
    fn title_bar_options(&self, cx: &GpuiApp) -> TitleBarOptions;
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
}

impl<S: Shell> ShellHandle<S> {
    /// Wraps a shell entity with its registration id.
    pub fn new(id: ShellId, entity: Entity<S>) -> Self {
        Self { id, entity }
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
        self.entity
            .update(cx, |shell, cx| shell.set_breakpoints(breakpoints, cx));
    }

    fn title_bar_options(&self, cx: &GpuiApp) -> TitleBarOptions {
        self.entity.read(cx).title_bar_options(cx)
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
    router: Entity<Router>,
    shells: HashMap<ShellId, Box<dyn AnyShell>>,
    shell_order: Vec<ShellId>,
    active_shell: ShellId,
    screens: HashMap<RouteKey, Option<AnyView>>,
    lifecycle: HashMap<RouteKey, Box<dyn ScreenLifecycle>>,
    registrations: HashMap<RouteKey, RegisteredScreen>,
    screen_types: HashMap<TypeId, RouteKey>,
    active_screen: Option<RouteKey>,
    dialogs: Vec<Box<dyn AnyOverlay>>,
    overlays: Overlays,
    toasts: Entity<ToastStack>,
    io: Io,
    initial_route: InitialRoute,
    _subscriptions: Vec<Subscription>,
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
    fn session_ended(&mut self, cx: &mut Context<Self>) {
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

    fn title_bar_options(&self, cx: &GpuiApp) -> TitleBarOptions {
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

    fn ensure_screen(&mut self, key: RouteKey, cx: &mut Context<Self>) {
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

        self.screens.insert(key, Some(view));
        if let Some(lifecycle) = lifecycle {
            self.lifecycle.insert(key, lifecycle);
        }
    }

    fn transition_to(&mut self, key: RouteKey, cx: &mut Context<Self>) {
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
        self.screen_types.retain(|_, registered| *registered != key);
        if was_active {
            self.active_screen = None;
            if let Some(shell) = self.shells.get_mut(&self.active_shell) {
                shell.clear_content(cx);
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
        let mut root = div().relative().size_full().overflow_hidden();
        root = root.child(div().absolute().inset_0().bg(rgb(0x17171f)));

        if let Some(shell) = self.shells.get(&self.active_shell) {
            root = root.child(div().absolute().inset_0().child(shell.view()));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routing::{AnyRoute, Route, RouteKey, RouteRegistration, Router};
    use crate::screen::{Screen, ScreenReg};
    use crate::shell::{FullscreenShell, ShellId, WorkspaceShell};
    use gpui::TestAppContext;
    use std::any::Any;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum TestRoute {
        Home,
        Detail,
        Settings,
    }

    impl TestRoute {
        fn variant_index(&self) -> usize {
            match self {
                TestRoute::Home => 0,
                TestRoute::Detail => 1,
                TestRoute::Settings => 2,
            }
        }
    }

    impl Route for TestRoute {
        fn route_key(&self) -> RouteKey {
            RouteKey::of::<Self>(self.variant_index())
        }
    }

    impl RouteRegistration for TestRoute {
        fn route_entries() -> Vec<(RouteKey, &'static str)> {
            vec![
                (RouteKey::of::<Self>(0), "TestRoute::Home"),
                (RouteKey::of::<Self>(1), "TestRoute::Detail"),
                (RouteKey::of::<Self>(2), "TestRoute::Settings"),
            ]
        }
    }

    impl AnyRoute for TestRoute {
        fn route_key(&self) -> RouteKey {
            Route::route_key(self)
        }

        fn as_any(&self) -> &dyn Any {
            self
        }

        fn into_any(self: Box<Self>) -> Box<dyn Any> {
            self
        }

        fn eq_route(&self, other: &dyn AnyRoute) -> bool {
            other.as_any().downcast_ref::<Self>() == Some(self)
        }
    }

    macro_rules! test_screen {
        ($name:ident, $route:expr) => {
            #[derive(Default)]
            struct $name {
                init_calls: usize,
                active_calls: usize,
                inactive_calls: usize,
                refresh_calls: usize,
                loading: bool,
            }

            impl $name {
                fn reg() -> ScreenReg {
                    let route = $route;
                    ScreenReg {
                        key: Route::route_key(&route),
                        shell: ShellId::DEFAULT,
                        factory: Box::new(|cx| AnyView::from(cx.new(|_| Self::default()))),
                        eager: false,
                    }
                }

                #[allow(dead_code)]
                fn eager_reg() -> ScreenReg {
                    let mut reg = Self::reg();
                    reg.eager = true;
                    reg
                }
            }

            impl Screen for $name {
                type Route = TestRoute;

                fn init(&mut self, _cx: &mut Context<Self>) {
                    self.init_calls += 1;
                }

                fn set_active(&mut self, _cx: &mut Context<Self>) {
                    self.active_calls += 1;
                }

                fn set_inactive(&mut self, _cx: &mut Context<Self>) {
                    self.inactive_calls += 1;
                }

                fn loading(&self, _cx: &gpui::App) -> bool {
                    self.loading
                }

                fn refresh(&mut self, _cx: &mut Context<Self>) {
                    self.refresh_calls += 1;
                }
            }

            impl Render for $name {
                fn render(
                    &mut self,
                    _window: &mut Window,
                    _cx: &mut Context<Self>,
                ) -> impl IntoElement {
                    div()
                }
            }
        };
    }

    test_screen!(HomeScreen, TestRoute::Home);
    test_screen!(DetailScreen, TestRoute::Detail);
    test_screen!(SettingsScreen, TestRoute::Settings);

    fn key(route: TestRoute) -> RouteKey {
        Route::route_key(&route)
    }

    fn boot(cx: &mut TestAppContext, app: App) {
        cx.update(|cx| app.run_in(cx));
        cx.run_until_parked();
    }

    fn home_screen(cx: &gpui::App) -> Entity<HomeScreen> {
        Root::global(cx)
            .read(cx)
            .screen_entity::<HomeScreen>(key(TestRoute::Home))
            .expect("home screen created")
    }

    fn detail_screen(cx: &gpui::App) -> Entity<DetailScreen> {
        Root::global(cx)
            .read(cx)
            .screen_entity::<DetailScreen>(key(TestRoute::Detail))
            .expect("detail screen created")
    }

    #[gpui::test]
    fn ftl_dir_invokes_the_registered_loader(cx: &mut TestAppContext) {
        use std::sync::{Arc, Mutex};

        let seen = Arc::new(Mutex::new(None));
        let seen_by_loader = Arc::clone(&seen);
        super::set_ftl_dir_loader(move |path| {
            *seen_by_loader.lock().unwrap() = Some(path.to_path_buf());
            Ok(())
        });

        let app = App::new("dev.greece.ftl-test")
            .initial(TestRoute::Home)
            .route(HomeScreen::reg())
            .route(DetailScreen::reg())
            .route(SettingsScreen::reg())
            .ftl_dir("/tmp/greece-app-locales");
        cx.update(|cx| app.run_in(cx));

        assert_eq!(
            seen.lock().unwrap().as_deref(),
            Some(std::path::Path::new("/tmp/greece-app-locales"))
        );
        super::clear_ftl_dir_loader();
    }

    #[gpui::test]
    fn app_boots_at_initial_route_with_one_window(cx: &mut TestAppContext) {
        let app = App::new("dev.greece.test")
            .title("Test")
            .initial(TestRoute::Home)
            .route(HomeScreen::reg())
            .route(DetailScreen::reg())
            .route(SettingsScreen::reg());
        boot(cx, app);

        assert_eq!(cx.windows().len(), 1);
        cx.update(|cx| {
            assert_eq!(Router::read(cx).current_key(), Some(key(TestRoute::Home)));
            let root = Root::global(cx);
            let root = root.read(cx);
            assert_eq!(root.active_shell(), ShellId::DEFAULT);
            assert!(root.has_shell(&ShellId::DEFAULT));
            assert_eq!(root.active_screen(), Some(key(TestRoute::Home)));
        });
    }

    #[test]
    fn default_min_size_is_480_by_400() {
        assert_eq!(DEFAULT_MIN_SIZE.width, px(480.0));
        assert_eq!(DEFAULT_MIN_SIZE.height, px(400.0));
    }

    #[gpui::test]
    fn custom_min_size_is_stored(cx: &mut TestAppContext) {
        let custom = size(px(800.0), px(600.0));
        let app = App::new("dev.greece.test")
            .min_size(custom)
            .initial(TestRoute::Home)
            .route(HomeScreen::reg())
            .route(DetailScreen::reg())
            .route(SettingsScreen::reg());
        // Run the builder far enough to prove the custom value is retained.
        assert_eq!(app.min_size, Some(custom));
        boot(cx, app);
        assert_eq!(cx.windows().len(), 1);
    }

    #[gpui::test]
    fn navigation_drives_lifecycle_and_lazy_creation(cx: &mut TestAppContext) {
        let app = App::new("dev.greece.test")
            .initial(TestRoute::Home)
            .route_with::<HomeScreen>(HomeScreen::reg())
            .route_with::<DetailScreen>(DetailScreen::reg())
            .route_with::<SettingsScreen>(SettingsScreen::reg());
        boot(cx, app);

        cx.update(|cx| {
            let home = home_screen(cx);
            let home = home.read(cx);
            assert_eq!(home.init_calls, 1);
            assert_eq!(home.active_calls, 1);
            assert_eq!(home.inactive_calls, 0);
            assert!(
                Root::global(cx)
                    .read(cx)
                    .screen_view(key(TestRoute::Detail))
                    .is_none(),
                "lazy screen must not exist before first navigation"
            );
        });

        cx.update(|cx| {
            routing::navigate(TestRoute::Detail, cx);
        });
        let detail_entity_id = cx.update(|cx| {
            let home = home_screen(cx);
            let detail = detail_screen(cx);
            let entity_id = detail.entity_id();
            let detail = detail.read(cx);
            assert_eq!(detail.init_calls, 1);
            assert_eq!(detail.active_calls, 1);
            assert_eq!(home.read(cx).inactive_calls, 1);
            entity_id
        });

        cx.update(|cx| {
            routing::back(cx);
        });
        cx.update(|cx| {
            let home = home_screen(cx);
            let detail = detail_screen(cx);
            assert_eq!(home.read(cx).active_calls, 2);
            assert_eq!(detail.read(cx).inactive_calls, 1);
        });

        cx.update(|cx| {
            routing::forward(cx);
        });
        cx.update(|cx| {
            let detail = detail_screen(cx);
            assert_eq!(detail.entity_id(), detail_entity_id);
            let detail = detail.read(cx);
            assert_eq!(detail.init_calls, 1, "lazy screen must be reused");
            assert_eq!(detail.active_calls, 2);
        });
    }

    #[gpui::test]
    fn eager_screen_is_created_at_startup(cx: &mut TestAppContext) {
        let app = App::new("dev.greece.test")
            .initial(TestRoute::Home)
            .route_with::<HomeScreen>(HomeScreen::reg())
            .route_with::<SettingsScreen>(SettingsScreen::eager_reg())
            .route(DetailScreen::reg());
        boot(cx, app);

        cx.update(|cx| {
            let root = Root::global(cx);
            let root = root.read(cx);
            let settings = root
                .screen_entity::<SettingsScreen>(key(TestRoute::Settings))
                .expect("eager screen created");
            assert_eq!(settings.read(cx).init_calls, 1);
            assert_eq!(settings.read(cx).active_calls, 0);
        });
    }

    #[gpui::test]
    fn destroy_active_screen_navigates_back_and_drops_it(cx: &mut TestAppContext) {
        let app = App::new("dev.greece.test")
            .initial(TestRoute::Home)
            .route_with::<HomeScreen>(HomeScreen::reg())
            .route_with::<DetailScreen>(DetailScreen::reg())
            .route_with::<SettingsScreen>(SettingsScreen::reg());
        boot(cx, app);

        cx.update(|cx| {
            routing::navigate(TestRoute::Detail, cx);
        });
        let detail_weak = cx.update(|cx| detail_screen(cx).downgrade());
        assert!(detail_weak.upgrade().is_some());

        let destroyed = cx.update(|cx| destroy_screen::<DetailScreen>(cx));
        assert!(destroyed);

        cx.update(|cx| {
            assert_eq!(Router::read(cx).current_key(), Some(key(TestRoute::Home)));
            let root = Root::global(cx);
            let root = root.read(cx);
            assert!(root.screen_view(key(TestRoute::Detail)).is_none());
            assert_eq!(home_screen(cx).read(cx).active_calls, 2);
        });
        assert!(
            detail_weak.upgrade().is_none(),
            "destroy_screen should drop the screen entity"
        );

        cx.update(|cx| {
            routing::navigate(TestRoute::Detail, cx);
        });
        cx.update(|cx| {
            let detail = detail_screen(cx);
            assert_eq!(detail.read(cx).init_calls, 1);
            assert_eq!(detail.read(cx).active_calls, 1);
        });
    }

    #[gpui::test]
    fn destroy_without_back_history_falls_back_to_initial_route(cx: &mut TestAppContext) {
        let app = App::new("dev.greece.test")
            .initial(TestRoute::Home)
            .route_with::<HomeScreen>(HomeScreen::reg())
            .route_with::<DetailScreen>(DetailScreen::reg())
            .route_with::<SettingsScreen>(SettingsScreen::reg());
        boot(cx, app);

        cx.update(|cx| {
            routing::navigate(TestRoute::Detail, cx);
            routing::back(cx);
            assert!(!routing::can_go_back(cx));
        });

        assert!(cx.update(|cx| destroy_screen::<HomeScreen>(cx)));
        cx.update(|cx| {
            assert_eq!(Router::read(cx).current_key(), Some(key(TestRoute::Home)));
            assert!(
                Root::global(cx)
                    .read(cx)
                    .screen_view(key(TestRoute::Home))
                    .is_none()
            );
        });
    }

    #[gpui::test]
    fn reload_action_skips_loading_screen(cx: &mut TestAppContext) {
        let app = App::new("dev.greece.test")
            .initial(TestRoute::Home)
            .route_with::<HomeScreen>(HomeScreen::reg())
            .route_with::<DetailScreen>(DetailScreen::reg())
            .route_with::<SettingsScreen>(SettingsScreen::reg());
        boot(cx, app);

        cx.update(|cx| cx.dispatch_action(&Reload));
        cx.update(|cx| {
            assert_eq!(home_screen(cx).read(cx).refresh_calls, 1);
        });

        cx.update(|cx| {
            home_screen(cx).update(cx, |screen, _| screen.loading = true);
        });
        cx.update(|cx| cx.dispatch_action(&Reload));
        cx.update(|cx| {
            assert_eq!(home_screen(cx).read(cx).refresh_calls, 1);
        });
    }

    #[gpui::test]
    fn shell_registrations_are_keyed_by_shell_id(cx: &mut TestAppContext) {
        let app = App::new("dev.greece.test")
            .initial(TestRoute::Home)
            .shell(WorkspaceShell::new())
            .shell(FullscreenShell::new())
            .route(HomeScreen::reg())
            .route(DetailScreen::reg())
            .route(SettingsScreen::reg());
        boot(cx, app);

        cx.update(|cx| {
            let root = Root::global(cx);
            let root = root.read(cx);
            assert!(root.has_shell(&ShellId::DEFAULT));
            assert!(root.has_shell(&ShellId::from_static("Fullscreen")));
        });
    }

    #[test]
    fn missing_screen_assertion_names_the_variant() {
        let app = App::new("dev.greece.test")
            .initial(TestRoute::Home)
            .route(HomeScreen::reg());
        let registered: HashSet<RouteKey> = app
            .routes
            .iter()
            .map(|registered| registered.reg.key)
            .collect();
        let panic = std::panic::catch_unwind(|| {
            for (_, assert) in &app.route_assertions {
                assert(&registered);
            }
        })
        .expect_err("missing registrations should panic");
        let message = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("");
        assert!(
            message.contains("TestRoute::Detail"),
            "unexpected panic: {message}"
        );
    }
}
