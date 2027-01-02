//! Turns an [`App`] builder into live GPUI entities and opens the window.
//!
//! Responsibility: the body of [`App::run_in`], split into small steps.

use super::*;
use gpui::Entity;

/// Bootstraps `app` into `cx`; see [`App::run_in`].
pub(super) fn run(app: App, cx: &mut GpuiApp) {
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
        storages,
        state_dir,
        secrets,
    } = app;

    let mut stores = stores;
    stores.insert(0, crate::persistence::ui_state::store_def());
    install_globals(cx, &routes, ftl_dir, theme);
    crate::persistence::init(cx, &bundle_id, storages, state_dir, &stores);
    crate::persistence::install_secrets(cx, &bundle_id, secrets);
    let io = Io::new();
    cx.set_global(io.clone());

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
    crate::persistence::ui_state::install(cx);
    crate::persistence::theme_sync::init(cx);
    let session_end = store::init_session(cx);

    cx.set_quit_mode(gpui::QuitMode::LastWindowClosed);
    cx.on_window_closed(|cx, _window| crate::persistence::save_all(cx))
        .detach();
    cx.on_app_quit(|cx| {
        crate::persistence::save_all(cx);
        async {}
    })
    .detach();

    let toasts = toast::init_toasts(cx);

    let shell_host = build_shell_host(cx, shells, nav_bar, breakpoints);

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
            shells: shell_host,
            screens: ScreenHost::new(registrations, screen_types),
            chrome: ChromeLayer::new(dialog_views, toasts, title.clone()),
            io: io.clone(),
            initial_route: initial,
            _subscriptions: Vec::new(),
        };
        subscribe_root(&mut root, &router, &session_end.entity(), cx);
        let eager_keys = root.screens.eager_keys();
        for key in eager_keys {
            root.ensure_screen(key, cx);
        }
        root
    });
    cx.set_global(RootHandle::new(root.clone()));
    root.update(cx, |root, cx| root.transition_to(initial_key, cx));

    open_main_window(cx, root, title, bundle_id, min_size);
}

/// Installs layout, config, nav registry, Fluent strings and the theme.
fn install_globals(
    cx: &mut GpuiApp,
    routes: &[RegisteredScreen],
    ftl_dir: Option<PathBuf>,
    theme: Option<Box<dyn FnOnce(&mut GpuiApp)>>,
) {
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
}

/// Registers user shells, then the built-in shells that are still missing.
fn build_shell_host(
    cx: &mut GpuiApp,
    shells: Vec<ShellRegistration>,
    nav_bar: bool,
    breakpoints: Breakpoints,
) -> ShellHost {
    let mut shell_host = ShellHost::new();
    for registration in shells {
        let (id, shell) = (registration.factory)(cx);
        shell_host.register(id, shell);
    }
    // Built-in shells are available unless the user registered the same id.
    // Append missing built-ins so user registrations keep their order.
    shell_host.ensure_builtin(
        ShellId::DEFAULT,
        move || WorkspaceShell::new().nav_bar(nav_bar),
        cx,
    );
    shell_host.ensure_builtin(
        ShellId::from_static("Fullscreen"),
        FullscreenShell::default,
        cx,
    );
    shell_host.set_breakpoints(breakpoints, cx);
    shell_host
}

/// Wires router moves and session end into the root.
fn subscribe_root(
    root: &mut Root,
    router: &Entity<Router>,
    session_end: &Entity<store::SessionEndEmitter>,
    cx: &mut Context<Root>,
) {
    let subscription = cx.subscribe(
        router,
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
        session_end,
        |root: &mut Root, _, _: &store::SessionEndEvent, cx: &mut Context<Root>| {
            root.session_ended(cx);
        },
    );
    root._subscriptions.push(session_subscription);
}

/// Opens the single main window around `root`.
fn open_main_window(
    cx: &mut GpuiApp,
    root: Entity<Root>,
    title: SharedString,
    bundle_id: String,
    min_size: Option<Size<Pixels>>,
) {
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
    let bounds = crate::persistence::window_sync::initial_bounds(cx, min_size, DEFAULT_BOUNDS_SIZE);
    let options = WindowOptions {
        window_bounds: Some(bounds),
        titlebar,
        app_id: Some(bundle_id),
        window_min_size: Some(min_size),
        ..Default::default()
    };
    cx.open_window(options, move |window, cx| {
        root.update(cx, |_, cx| {
            crate::persistence::window_sync::watch(window, cx);
        });
        root
    })
    .detach_and_log_err(cx);
}
