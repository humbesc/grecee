use super::resize::client_resize_edges;
use super::title_bar::{
    DEFAULT_CLIENT_TITLE_BAR_HEIGHT, TitleBarContent, available_window_buttons,
    client_title_bar_height, client_title_bar_visible, window_control_available,
};
use super::*;

use crate::layout::LayoutContext;
use crate::room::{AppWidth, Room};
use crate::routing::{self, AnyRoute, Route, RouteKey, RouteRegistration, Router};
use crate::screen::{Screen, ScreenReg};
use crate::shell::{
    Footing, FullscreenShell, Panel, Region, RegionOverrides, Shell, ShellId, TitleBarOptions,
    WorkspaceShell,
};
use gpui::{
    AnyView, AppContext, Context, Decorations, Entity, InteractiveElement, IntoElement, Modifiers,
    MouseButton, Render, ResizeEdge, Styled, Subscription, TestAppContext, Tiling,
    VisualTestContext, Window, WindowButton, WindowControls, div, px, size,
};
use std::any::Any;
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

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
                    name: "",
                    key: Route::route_key(&route),
                    shell: ShellId::DEFAULT,
                    factory: Box::new(|cx| AnyView::from(cx.new(|_| Self::default()))),
                    eager: false,
                    nav: None,
                    route_factory: None,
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

fn render_frame(visual: &mut VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    visual.run_until_parked();
}

#[derive(Default, greece_macros::Store)]
struct ShellFactoryStore {
    value: usize,
}

struct FactoryPanel {
    observed_value: usize,
    _subscription: Subscription,
}

impl Render for FactoryPanel {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

struct MarkerPanel;

impl Render for MarkerPanel {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

struct RenderProbe {
    rendered: Rc<Cell<bool>>,
}

impl Render for RenderProbe {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.rendered.set(true);
        div()
    }
}

struct CustomShell;

impl Render for CustomShell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl crate::shell::ShellChrome for CustomShell {
    fn id(&self) -> ShellId {
        ShellId::from_static("Custom")
    }

    fn title_bar_options(&self, _cx: &gpui::App) -> TitleBarOptions {
        TitleBarOptions::default()
    }

    fn footing(&self, _window: &Window, _cx: &gpui::App) -> Footing {
        Footing::zero()
    }
}

impl crate::shell::ShellContent for CustomShell {
    fn set_content(&mut self, _view: AnyView, _cx: &mut Context<Self>) {}

    fn layout_context(&self, _window: &Window, _cx: &gpui::App) -> LayoutContext {
        LayoutContext::default()
    }
}

impl Shell for CustomShell {}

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

#[gpui::test]
fn app_without_shell_registrations_installs_both_builtins(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.builtin-shells")
        .initial(TestRoute::Home)
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    cx.update(|cx| {
        let root = Root::global(cx);
        let root = root.read(cx);
        assert!(root.has_shell(&ShellId::DEFAULT));
        assert!(root.has_shell(&ShellId::from_static("Fullscreen")));
        assert!(
            root.shells
                .get(&ShellId::DEFAULT)
                .expect("workspace shell")
                .as_any()
                .downcast_ref::<Entity<WorkspaceShell>>()
                .is_some(),
            "Workspace must be a WorkspaceShell"
        );
        assert!(
            root.shells
                .get(&ShellId::from_static("Fullscreen"))
                .expect("fullscreen shell")
                .as_any()
                .downcast_ref::<Entity<FullscreenShell>>()
                .is_some(),
            "Fullscreen must be a FullscreenShell"
        );
        assert_eq!(
            root.shells.order,
            vec![ShellId::DEFAULT, ShellId::from_static("Fullscreen")]
        );
    });
}

#[gpui::test]
fn user_workspace_shell_with_custom_panels_is_not_replaced(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.user-workspace")
        .initial(TestRoute::Home)
        .shell_with(|cx| {
            let panel = cx.new(|_| MarkerPanel);
            WorkspaceShell::new().region(Region::Left, Panel::new(panel))
        })
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    cx.update(|cx| {
        let root = Root::global(cx);
        let root = root.read(cx);
        let shell = root
            .shells
            .get(&ShellId::DEFAULT)
            .expect("workspace shell")
            .as_any()
            .downcast_ref::<Entity<WorkspaceShell>>()
            .expect("workspace shell entity")
            .clone();
        let shell = shell.read(cx);
        assert!(
            shell
                .panel(Region::Left)
                .expect("user panel")
                .view()
                .clone()
                .downcast::<MarkerPanel>()
                .is_ok(),
            "the user's workspace configuration must survive"
        );
        assert!(root.has_shell(&ShellId::from_static("Fullscreen")));
        assert_eq!(
            root.shells
                .order
                .iter()
                .filter(|id| **id == ShellId::DEFAULT)
                .count(),
            1,
            "the built-in must not duplicate the user's workspace shell"
        );
    });
}

#[gpui::test]
fn user_fullscreen_shell_is_not_replaced(cx: &mut TestAppContext) {
    let rendered = Rc::new(Cell::new(false));
    let probe_rendered = Rc::clone(&rendered);
    let app = App::new("dev.greece.user-fullscreen")
        .initial(TestRoute::Home)
        .shell_with(move |cx| {
            let probe = cx.new(|_| RenderProbe {
                rendered: Rc::clone(&probe_rendered),
            });
            FullscreenShell::new().content(probe)
        })
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    cx.update(|cx| {
        let root = Root::global(cx);
        root.update(cx, |root, cx| {
            root.shells.active = ShellId::from_static("Fullscreen");
            cx.notify();
        });
    });
    render_frame(&mut visual);

    assert!(
        rendered.get(),
        "the user's FullscreenShell must still be registered"
    );
}

#[gpui::test]
fn custom_shell_registers_alongside_builtin_shells(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.custom-shell")
        .initial(TestRoute::Home)
        .shell(CustomShell)
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    cx.update(|cx| {
        let root = Root::global(cx);
        let root = root.read(cx);
        assert!(root.has_shell(&ShellId::from_static("Custom")));
        assert!(root.has_shell(&ShellId::DEFAULT));
        assert!(root.has_shell(&ShellId::from_static("Fullscreen")));
        assert_eq!(
            root.shells.order,
            vec![
                ShellId::from_static("Custom"),
                ShellId::DEFAULT,
                ShellId::from_static("Fullscreen"),
            ],
            "custom registrations keep their order and built-ins are appended"
        );
    });
}

#[gpui::test]
fn shell_factory_runs_after_globals_and_builds_panels(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.shell-factory")
        .initial(TestRoute::Home)
        .shell_with(|cx| {
            assert!(
                cx.try_global::<RouterHandle>().is_some(),
                "router global must exist before shell factories run"
            );
            assert_eq!(
                ShellFactoryStore::global(cx).read(cx).value,
                0,
                "store global must exist before shell factories run"
            );

            let panel = cx.new(|cx| {
                let store = ShellFactoryStore::global(cx);
                let observed_value = store.read(cx).value;
                let subscription = cx.observe(&store, |panel: &mut FactoryPanel, store, cx| {
                    panel.observed_value = store.read(cx).value;
                    cx.notify();
                });
                FactoryPanel {
                    observed_value,
                    _subscription: subscription,
                }
            });

            WorkspaceShell::new().region(Region::Left, Panel::new(panel))
        })
        .store::<ShellFactoryStore>()
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let panel = cx.update(|cx| {
        let root = Root::global(cx);
        let root = root.read(cx);
        assert!(root.has_shell(&ShellId::DEFAULT));
        let shell = root
            .shells
            .get(&ShellId::DEFAULT)
            .expect("factory shell registered");
        let shell = shell
            .as_any()
            .downcast_ref::<Entity<WorkspaceShell>>()
            .expect("workspace shell entity")
            .clone();
        shell
            .read(cx)
            .panel(Region::Left)
            .expect("panel created by shell factory")
            .view()
            .clone()
            .downcast::<FactoryPanel>()
            .expect("factory panel entity")
    });
    assert_eq!(
        cx.update(|cx| panel.read_with(cx, |panel, _| panel.observed_value)),
        0
    );

    cx.update(|cx| {
        ShellFactoryStore::global(cx).update(cx, |store, cx| {
            store.value = 42;
            cx.notify();
        });
    });

    assert_eq!(
        cx.update(|cx| panel.read_with(cx, |panel, _| panel.observed_value)),
        42
    );
}

#[gpui::test]
fn named_shell_factory_uses_explicit_id(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.named-shell-factory")
        .initial(TestRoute::Home)
        .shell_named_with("FactoryShell", |cx| {
            assert!(cx.try_global::<RouterHandle>().is_some());
            WorkspaceShell::new()
        })
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    cx.update(|cx| {
        let root = Root::global(cx);
        let root = root.read(cx);
        assert!(root.has_shell(&ShellId::from_static("FactoryShell")));
        assert!(root.has_shell(&ShellId::DEFAULT));
        assert!(root.has_shell(&ShellId::from_static("Fullscreen")));
        assert_eq!(
            root.shells.order,
            vec![
                ShellId::from_static("FactoryShell"),
                ShellId::DEFAULT,
                ShellId::from_static("Fullscreen"),
            ]
        );
    });
}

#[gpui::test]
fn client_title_bar_renders_controls_and_offsets_shell(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.client-titlebar")
        .title("Client Chrome")
        .initial(TestRoute::Home)
        .shell(
            WorkspaceShell::new()
                .with_title_bar_options(TitleBarOptions::default().with_height(px(44.0))),
        )
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    render_frame(&mut visual);

    assert!(
        visual.debug_bounds("greece-titlebar").is_none(),
        "server decorations already provide native chrome"
    );
    assert_eq!(
        visual
            .debug_bounds("greece-shell-host")
            .expect("shell host")
            .origin
            .y,
        px(0.0)
    );

    let platform = visual.platform_window();
    platform.simulate_decorations_change(Decorations::Client {
        tiling: Tiling::default(),
    });
    render_frame(&mut visual);

    let title_bar = visual
        .debug_bounds("greece-titlebar")
        .expect("client title bar");
    assert_eq!(title_bar.origin.y, px(0.0));
    assert_eq!(title_bar.size.height, px(44.0));
    assert_eq!(
        visual
            .debug_bounds("greece-shell-host")
            .expect("shell host")
            .origin
            .y,
        px(44.0)
    );

    let minimize = visual
        .debug_bounds("greece-titlebar-minimize")
        .expect("minimize button");
    let maximize = visual
        .debug_bounds("greece-titlebar-maximize")
        .expect("maximize button");
    assert!(
        visual.debug_bounds("greece-titlebar-close").is_some(),
        "close button"
    );

    visual.simulate_click(minimize.center(), Modifiers::none());
    assert_eq!(platform.minimize_count(), 1);

    visual.simulate_click(maximize.center(), Modifiers::none());
    assert!(visual.update(|window, _| window.is_maximized()));

    let drag = visual
        .debug_bounds("greece-titlebar-drag")
        .expect("drag region");
    visual.simulate_mouse_down(drag.center(), MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_up(drag.center(), MouseButton::Left, Modifiers::none());
    assert_eq!(platform.window_move_count(), 1);
}

#[gpui::test]
fn client_resize_regions_overlay_title_bar_and_track_tiling(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.client-resize")
        .title("Client Chrome")
        .initial(TestRoute::Home)
        .shell(
            WorkspaceShell::new()
                .with_title_bar_options(TitleBarOptions::default().with_height(px(44.0))),
        )
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    let platform = visual.platform_window();
    render_frame(&mut visual);

    for name in [
        "greece-resize-top",
        "greece-resize-top-right",
        "greece-resize-right",
        "greece-resize-bottom-right",
        "greece-resize-bottom",
        "greece-resize-bottom-left",
        "greece-resize-left",
        "greece-resize-top-left",
    ] {
        assert!(
            visual.debug_bounds(name).is_none(),
            "server decorations must not add {name}"
        );
    }

    platform.simulate_decorations_change(Decorations::Client {
        tiling: Tiling::default(),
    });
    render_frame(&mut visual);

    let title_bar = visual
        .debug_bounds("greece-titlebar")
        .expect("client title bar");
    assert_eq!(title_bar.bottom(), px(44.0));

    let top_left = visual
        .debug_bounds("greece-resize-top-left")
        .expect("top-left resize corner");
    assert_eq!(top_left.origin.x, px(0.0));
    assert_eq!(top_left.origin.y, px(0.0));
    assert_eq!(top_left.size, size(px(12.0), px(12.0)));

    let top = visual
        .debug_bounds("greece-resize-top")
        .expect("top resize edge");
    assert_eq!(top.origin.x, px(12.0));
    assert_eq!(top.origin.y, px(0.0));
    assert_eq!(top.size.height, px(6.0));

    let top_right = visual
        .debug_bounds("greece-resize-top-right")
        .expect("top-right resize corner");
    assert_eq!(top_right.origin.y, px(0.0));

    let viewport = visual.update(|window, _| window.viewport_size());
    assert_eq!(
        top_right.origin.x + top_right.size.width,
        viewport.width,
        "top-right corner stays on the window edge"
    );

    let left = visual
        .debug_bounds("greece-resize-left")
        .expect("left resize edge");
    assert_eq!(left.origin.y, top_left.bottom());

    let bottom = visual
        .debug_bounds("greece-resize-bottom")
        .expect("bottom resize edge");
    assert_eq!(bottom.origin.x, px(12.0));
    assert_eq!(bottom.bottom(), viewport.height);

    let bottom_right = visual
        .debug_bounds("greece-resize-bottom-right")
        .expect("bottom-right resize corner");
    assert_eq!(bottom_right.right(), viewport.width);
    assert_eq!(bottom_right.bottom(), viewport.height);

    platform.simulate_decorations_change(Decorations::Client {
        tiling: Tiling {
            top: true,
            ..Tiling::default()
        },
    });
    render_frame(&mut visual);

    for name in [
        "greece-resize-top",
        "greece-resize-top-left",
        "greece-resize-top-right",
    ] {
        assert!(
            visual.debug_bounds(name).is_none(),
            "tiled top edge must not add {name}"
        );
    }
    let left = visual
        .debug_bounds("greece-resize-left")
        .expect("left resize edge remains");
    assert_eq!(left.origin.y, px(0.0));
    assert!(
        visual.debug_bounds("greece-resize-bottom").is_some(),
        "untiled bottom edge keeps its resize hit area"
    );
}

#[gpui::test]
fn client_title_bar_controls_stay_above_top_resize_handles(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.client-controls-over-resize")
        .title("Client Chrome")
        .initial(TestRoute::Home)
        .shell(
            WorkspaceShell::new()
                .with_title_bar_options(TitleBarOptions::default().with_height(px(44.0))),
        )
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    let platform = visual.platform_window();
    platform.simulate_decorations_change(Decorations::Client {
        tiling: Tiling::default(),
    });
    render_frame(&mut visual);

    let close = visual
        .debug_bounds("greece-titlebar-close")
        .expect("close button");
    let corner = visual
        .debug_bounds("greece-resize-top-right")
        .expect("top-right resize corner");
    let click = gpui::point(close.right() - px(2.0), close.top() + px(2.0));
    assert!(
        corner.contains(&click),
        "the test point must overlap the resize corner"
    );

    // The buttons leave the outer 6px of the window free, so the outer L of
    // the corner handle still resizes.
    let viewport = visual.update(|window, _| window.viewport_size());
    assert_eq!(close.top(), px(6.0));
    assert_eq!(close.right(), viewport.width - px(6.0));
    for outer in [
        gpui::point(viewport.width - px(2.0), px(2.0)),
        gpui::point(viewport.width - px(2.0), px(10.0)),
        gpui::point(viewport.width - px(10.0), px(2.0)),
    ] {
        assert!(corner.contains(&outer));
        assert!(!close.contains(&outer), "{outer:?} must stay resizable");
    }

    visual.simulate_click(click, Modifiers::none());
    cx.run_until_parked();
    assert!(
        cx.windows().is_empty(),
        "window controls must receive clicks above the top resize corner"
    );
}

#[gpui::test]
fn client_title_bar_close_button_closes_window(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.client-titlebar-close")
        .title("Client Chrome")
        .initial(TestRoute::Home)
        .shell(WorkspaceShell::new())
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    let platform = visual.platform_window();
    platform.simulate_decorations_change(Decorations::Client {
        tiling: Tiling::default(),
    });
    render_frame(&mut visual);

    let close = visual
        .debug_bounds("greece-titlebar-close")
        .expect("close button");
    visual.simulate_click(close.center(), Modifiers::none());
    cx.run_until_parked();

    assert!(cx.windows().is_empty());
}

#[gpui::test]
fn integrated_title_bar_controls_leave_room_for_shell(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.integrated-titlebar")
        .title("Integrated Chrome")
        .initial(TestRoute::Home)
        .shell(
            WorkspaceShell::new().with_title_bar_options(TitleBarOptions {
                integrated_controls: true,
                ..TitleBarOptions::default()
            }),
        )
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    let platform = visual.platform_window();
    platform.simulate_decorations_change(Decorations::Client {
        tiling: Tiling::default(),
    });
    render_frame(&mut visual);

    assert!(visual.debug_bounds("greece-titlebar-drag").is_some());
    assert!(visual.debug_bounds("greece-titlebar-minimize").is_none());
    assert!(visual.debug_bounds("greece-titlebar-maximize").is_none());
    assert!(visual.debug_bounds("greece-titlebar-close").is_none());
}

#[gpui::test]
fn controls_only_renders_for_server_decorations_without_title_or_drag(cx: &mut TestAppContext) {
    let mut home = HomeScreen::reg();
    home.shell = ShellId::from_static("Fullscreen");

    let app = App::new("dev.greece.fullscreen-server-controls")
        .title("Fullscreen Controls")
        .initial(TestRoute::Home)
        .shell(FullscreenShell::new())
        .route(home)
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    let platform = visual.platform_window();
    assert_eq!(
        visual.update(|window, _| window.window_decorations()),
        Decorations::Server
    );
    render_frame(&mut visual);

    assert!(visual.debug_bounds("greece-titlebar").is_none());
    assert!(visual.debug_bounds("greece-titlebar-drag").is_none());
    assert!(visual.debug_bounds("greece-controls-only").is_some());
    assert_eq!(visual.update(|window, _| window.window_title()), "");
    assert_eq!(
        visual
            .debug_bounds("greece-shell-host")
            .expect("shell host")
            .origin
            .y,
        px(0.0)
    );

    let minimize = visual
        .debug_bounds("greece-titlebar-minimize")
        .expect("minimize button");
    let maximize = visual
        .debug_bounds("greece-titlebar-maximize")
        .expect("maximize button");
    visual.simulate_click(minimize.center(), Modifiers::none());
    assert_eq!(platform.minimize_count(), 1);
    visual.simulate_click(maximize.center(), Modifiers::none());
    assert!(visual.update(|window, _| window.is_maximized()));

    render_frame(&mut visual);
    let close = visual
        .debug_bounds("greece-titlebar-close")
        .expect("close button");
    visual.simulate_click(close.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.windows().is_empty());
}

#[gpui::test]
fn controls_only_stays_above_client_resize_regions(cx: &mut TestAppContext) {
    let mut home = HomeScreen::reg();
    home.shell = ShellId::from_static("Fullscreen");

    let app = App::new("dev.greece.fullscreen-client-controls")
        .title("Fullscreen Controls")
        .initial(TestRoute::Home)
        .shell(FullscreenShell::new())
        .route(home)
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    let platform = visual.platform_window();
    platform.simulate_decorations_change(Decorations::Client {
        tiling: Tiling::default(),
    });
    render_frame(&mut visual);

    assert!(visual.debug_bounds("greece-titlebar").is_none());
    assert!(visual.debug_bounds("greece-titlebar-drag").is_none());
    assert_eq!(
        visual
            .debug_bounds("greece-shell-host")
            .expect("shell host")
            .origin
            .y,
        px(0.0)
    );

    let close = visual
        .debug_bounds("greece-titlebar-close")
        .expect("close button");
    let resize_corner = visual
        .debug_bounds("greece-resize-top-right")
        .expect("top-right resize corner");
    let click = gpui::point(close.right() - px(2.0), close.top() + px(2.0));
    assert!(
        resize_corner.contains(&click),
        "the test point must overlap the resize region"
    );

    visual.simulate_click(click, Modifiers::none());
    cx.run_until_parked();
    assert!(
        cx.windows().is_empty(),
        "the controls overlay must receive clicks above resize handles"
    );
}

#[test]
fn client_title_bar_visibility_and_height_follow_shell_options() {
    let client = Decorations::Client {
        tiling: Tiling::default(),
    };
    let options = TitleBarOptions::default();
    let controls_only = TitleBarOptions::controls_only();

    assert!(!client_title_bar_visible(Decorations::Server, options));
    assert!(client_title_bar_visible(client, options));
    assert!(!client_title_bar_visible(client, TitleBarOptions::hidden()));
    assert!(!client_title_bar_visible(
        Decorations::Server,
        controls_only
    ));
    assert!(!client_title_bar_visible(client, controls_only));
    assert!(!client_title_bar_visible(
        client,
        TitleBarOptions {
            controls_only: true,
            ..TitleBarOptions::default()
        }
    ));

    assert_eq!(
        client_title_bar_height(options),
        DEFAULT_CLIENT_TITLE_BAR_HEIGHT
    );
    assert_eq!(
        client_title_bar_height(options.with_height(px(40.0))),
        px(40.0)
    );
}

#[test]
fn client_resize_edges_follow_decorations_and_tiling() {
    let client = Decorations::Client {
        tiling: Tiling::default(),
    };

    assert_eq!(
        client_resize_edges(Decorations::Server).collect::<Vec<_>>(),
        Vec::<ResizeEdge>::new()
    );
    assert_eq!(
        client_resize_edges(client).collect::<Vec<_>>(),
        vec![
            ResizeEdge::Top,
            ResizeEdge::TopRight,
            ResizeEdge::Right,
            ResizeEdge::BottomRight,
            ResizeEdge::Bottom,
            ResizeEdge::BottomLeft,
            ResizeEdge::Left,
            ResizeEdge::TopLeft,
        ]
    );

    let top_tiled = Decorations::Client {
        tiling: Tiling {
            top: true,
            ..Tiling::default()
        },
    };
    assert_eq!(
        client_resize_edges(top_tiled).collect::<Vec<_>>(),
        vec![
            ResizeEdge::Right,
            ResizeEdge::BottomRight,
            ResizeEdge::Bottom,
            ResizeEdge::BottomLeft,
            ResizeEdge::Left,
        ]
    );

    let left_tiled = Decorations::Client {
        tiling: Tiling {
            left: true,
            ..Tiling::default()
        },
    };
    assert_eq!(
        client_resize_edges(left_tiled).collect::<Vec<_>>(),
        vec![
            ResizeEdge::Top,
            ResizeEdge::TopRight,
            ResizeEdge::Right,
            ResizeEdge::BottomRight,
            ResizeEdge::Bottom,
        ]
    );

    let fully_tiled = Decorations::Client {
        tiling: Tiling::tiled(),
    };
    assert!(client_resize_edges(fully_tiled).next().is_none());
}

#[test]
fn client_title_bar_controls_respect_platform_capabilities() {
    let controls = WindowControls {
        fullscreen: false,
        maximize: false,
        minimize: false,
        window_menu: false,
    };

    assert!(!window_control_available(WindowButton::Minimize, controls));
    assert!(!window_control_available(WindowButton::Maximize, controls));
    assert!(window_control_available(WindowButton::Close, controls));
    assert!(window_control_available(
        WindowButton::Minimize,
        WindowControls::default()
    ));
    assert!(window_control_available(
        WindowButton::Maximize,
        WindowControls::default()
    ));
    assert_eq!(
        available_window_buttons(controls).collect::<Vec<_>>(),
        vec![WindowButton::Close]
    );
    assert_eq!(
        available_window_buttons(WindowControls::default()).collect::<Vec<_>>(),
        vec![
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close,
        ]
    );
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

#[derive(Default)]
struct OverrideHomeScreen {
    shell_regions_calls: usize,
    override_panel: Option<Entity<MarkerPanel>>,
}

impl OverrideHomeScreen {
    fn reg() -> ScreenReg {
        ScreenReg {
            name: "",
            key: Route::route_key(&TestRoute::Home),
            shell: ShellId::DEFAULT,
            factory: Box::new(|cx| AnyView::from(cx.new(|_| Self::default()))),
            eager: false,
            nav: None,
            route_factory: None,
        }
    }
}

impl Screen for OverrideHomeScreen {
    type Route = TestRoute;

    fn shell_regions(&mut self, cx: &mut Context<Self>) -> RegionOverrides {
        self.shell_regions_calls += 1;
        let panel = cx.new(|_| MarkerPanel);
        self.override_panel = Some(panel.clone());
        RegionOverrides::new()
            .set(Region::Left, Panel::new(panel).inline_size(px(100.0)))
            .hide(Region::Right)
    }
}

impl Render for OverrideHomeScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn workspace_entity(cx: &gpui::App) -> Entity<WorkspaceShell> {
    Root::global(cx)
        .read(cx)
        .shells
        .get(&ShellId::DEFAULT)
        .expect("workspace shell")
        .as_any()
        .downcast_ref::<Entity<WorkspaceShell>>()
        .expect("workspace shell entity")
        .clone()
}

#[gpui::test]
fn screen_region_overrides_are_cached_and_restored_on_navigation(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.screen-regions")
        .initial(TestRoute::Home)
        .shell_with(|cx| {
            let left = cx.new(|_| MarkerPanel);
            let right = cx.new(|_| MarkerPanel);
            WorkspaceShell::new()
                .region(Region::Left, Panel::new(left).inline_size(px(240.0)))
                .region(Region::Right, Panel::new(right).inline_size(px(100.0)))
        })
        .route_with::<OverrideHomeScreen>(OverrideHomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    render_frame(&mut visual);

    let (default_left, default_right) = cx.update(|cx| {
        let shell = workspace_entity(cx);
        let shell = shell.read(cx);
        (
            shell
                .default_panel(Region::Left)
                .expect("left default")
                .view()
                .entity_id(),
            shell
                .default_panel(Region::Right)
                .expect("right default")
                .view()
                .entity_id(),
        )
    });

    let override_panel = cx.update(|cx| {
        let root = Root::global(cx);
        let root = root.read(cx);
        let home = root
            .screen_entity::<OverrideHomeScreen>(key(TestRoute::Home))
            .expect("home screen");
        let home = home.read(cx);
        assert_eq!(home.shell_regions_calls, 1);
        let override_panel = home.override_panel.clone().expect("override panel");

        let shell = workspace_entity(cx);
        let shell = shell.read(cx);
        assert_eq!(
            shell
                .panel(Region::Left)
                .expect("left override")
                .view()
                .entity_id(),
            override_panel.entity_id()
        );
        assert!(!shell.has_region(Region::Right));
        assert_eq!(
            shell
                .default_panel(Region::Left)
                .expect("left default")
                .view()
                .entity_id(),
            default_left
        );
        assert_eq!(
            shell
                .default_panel(Region::Right)
                .expect("right default")
                .view()
                .entity_id(),
            default_right
        );
        override_panel
    });

    let viewport = visual.update(|window, _| window.viewport_size());
    let layout = visual.read(|cx| cx.global::<LayoutContext>().clone());
    assert_eq!(layout.content_width, viewport.width - px(150.0));
    assert_eq!(layout.safe_insets.left, px(150.0));
    assert_eq!(layout.safe_insets.right, px(0.0));

    // A screen without overrides inherits the shell defaults.
    cx.update(|cx| routing::navigate(TestRoute::Detail, cx));
    render_frame(&mut visual);
    cx.update(|cx| {
        let shell = workspace_entity(cx);
        let shell = shell.read(cx);
        assert_eq!(
            shell
                .panel(Region::Left)
                .expect("left default")
                .view()
                .entity_id(),
            default_left
        );
        assert_eq!(
            shell
                .panel(Region::Right)
                .expect("right default")
                .view()
                .entity_id(),
            default_right
        );
        let layout = cx.global::<LayoutContext>();
        assert_eq!(layout.content_width, viewport.width - px(390.0));
        assert_eq!(layout.safe_insets.left, px(240.0));
        assert_eq!(layout.safe_insets.right, px(150.0));
    });

    // Returning restores the cached override and its original panel entity.
    cx.update(|cx| routing::back(cx));
    render_frame(&mut visual);
    cx.update(|cx| {
        let root = Root::global(cx);
        let root = root.read(cx);
        let home = root
            .screen_entity::<OverrideHomeScreen>(key(TestRoute::Home))
            .expect("home screen");
        let home = home.read(cx);
        assert_eq!(
            home.shell_regions_calls, 1,
            "shell_regions must run once per created screen"
        );

        let shell = workspace_entity(cx);
        let shell = shell.read(cx);
        assert_eq!(
            shell
                .panel(Region::Left)
                .expect("left override restored")
                .view()
                .entity_id(),
            override_panel.entity_id()
        );
        assert!(!shell.has_region(Region::Right));
    });
}

struct RecordingShell {
    id: ShellId,
    apply_calls: usize,
    overrides: RegionOverrides,
}

impl RecordingShell {
    fn new(id: &'static str) -> Self {
        Self {
            id: ShellId::from_static(id),
            apply_calls: 0,
            overrides: RegionOverrides::new(),
        }
    }
}

impl Render for RecordingShell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl crate::shell::ShellChrome for RecordingShell {
    fn id(&self) -> ShellId {
        self.id.clone()
    }

    fn title_bar_options(&self, _cx: &gpui::App) -> TitleBarOptions {
        TitleBarOptions::default()
    }

    fn footing(&self, _window: &Window, _cx: &gpui::App) -> Footing {
        Footing::zero()
    }
}

impl crate::shell::ShellContent for RecordingShell {
    fn set_content(&mut self, _view: AnyView, _cx: &mut Context<Self>) {}

    fn layout_context(&self, _window: &Window, _cx: &gpui::App) -> LayoutContext {
        LayoutContext::default()
    }
}

impl crate::shell::ShellRegions for RecordingShell {
    fn set_region_overrides(&mut self, overrides: RegionOverrides, cx: &mut Context<Self>) {
        self.apply_calls += 1;
        self.overrides = overrides;
        cx.notify();
    }
}

impl Shell for RecordingShell {
    fn capabilities() -> crate::shell::ShellCapabilities<Self> {
        crate::shell::ShellCapabilities::none().regions()
    }
}

#[derive(Default)]
struct RecordingScreen;

impl RecordingScreen {
    fn reg() -> ScreenReg {
        ScreenReg {
            name: "",
            key: Route::route_key(&TestRoute::Settings),
            shell: ShellId::from_static("Recording"),
            factory: Box::new(|cx| AnyView::from(cx.new(|_| Self))),
            eager: false,
            nav: None,
            route_factory: None,
        }
    }
}

impl Screen for RecordingScreen {
    type Route = TestRoute;

    fn shell_regions(&mut self, cx: &mut Context<Self>) -> RegionOverrides {
        let panel = cx.new(|_| MarkerPanel);
        RegionOverrides::new()
            .set(Region::Right, panel)
            .hide(Region::Floating)
    }
}

impl Render for RecordingScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn recording_shell(cx: &gpui::App) -> Entity<RecordingShell> {
    Root::global(cx)
        .read(cx)
        .shells
        .get(&ShellId::from_static("Recording"))
        .expect("recording shell")
        .as_any()
        .downcast_ref::<Entity<RecordingShell>>()
        .expect("recording shell entity")
        .clone()
}

#[gpui::test]
fn shell_changes_apply_arriving_screen_overrides(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.screen-shell-overrides")
        .initial(TestRoute::Home)
        .shell(RecordingShell::new("Recording"))
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route_with::<RecordingScreen>(RecordingScreen::reg());
    boot(cx, app);

    cx.update(|cx| routing::navigate(TestRoute::Settings, cx));
    cx.run_until_parked();

    cx.update(|cx| {
        let root = Root::global(cx);
        assert_eq!(
            root.read(cx).active_shell(),
            ShellId::from_static("Recording")
        );
        let shell = recording_shell(cx);
        let shell = shell.read(cx);
        assert_eq!(shell.apply_calls, 1);
        assert_eq!(shell.overrides.len(), 2);
        assert!(shell.overrides.contains(Region::Right));
        assert!(shell.overrides.contains(Region::Floating));
    });

    // Leaving the shell does not push the previous screen's overrides into it.
    cx.update(|cx| routing::navigate(TestRoute::Home, cx));
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| recording_shell(cx).read(cx).apply_calls), 1);

    // Returning re-applies the cached overrides to the newly active shell.
    cx.update(|cx| routing::navigate(TestRoute::Settings, cx));
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = recording_shell(cx);
        let shell = shell.read(cx);
        assert_eq!(shell.apply_calls, 2);
        assert_eq!(shell.overrides.len(), 2);
    });
}

#[allow(deprecated)]
#[gpui::test]
fn shell_registration_aliases_match_shell_methods(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.shell-aliases")
        .initial(TestRoute::Home)
        .register_shell(WorkspaceShell::new())
        .register_shell_with(|_| FullscreenShell::new())
        .register_shell_named("NamedAlias", CustomShell)
        .register_shell_named_with("NamedFactoryAlias", |_| CustomShell)
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    cx.update(|cx| {
        let root = Root::global(cx);
        let root = root.read(cx);
        for id in [
            ShellId::DEFAULT,
            ShellId::from_static("Fullscreen"),
            ShellId::from_static("NamedAlias"),
            ShellId::from_static("NamedFactoryAlias"),
        ] {
            assert!(root.has_shell(&id), "missing shell {id:?}");
        }
    });
}

#[gpui::test]
fn default_workspace_nav_uses_metadata_and_app_width(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.nav")
        .initial(TestRoute::Home)
        .route_with::<HomeScreen>(
            HomeScreen::reg()
                .nav("Home", "icons/home.svg")
                .group("Main"),
        )
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    render_frame(&mut visual);

    let layout = visual.read(|cx| cx.global::<LayoutContext>().clone());
    assert_eq!(layout.app_width, AppWidth::Wide);
    assert_eq!(layout.safe_insets.left, px(200.0));
    assert!(visual.read(|cx| { workspace_entity(cx).read(cx).has_region(Region::Left) }));

    visual.simulate_resize(Size::new(px(400.0), px(800.0)));
    render_frame(&mut visual);
    let layout = visual.read(|cx| cx.global::<LayoutContext>().clone());
    assert_eq!(layout.app_width, AppWidth::Narrow);
    assert_eq!(layout.safe_insets.left, px(64.0));
    assert_eq!(layout.content_width, px(336.0));
    assert_eq!(layout.room, Room::Tiny);
}

#[gpui::test]
fn default_workspace_nav_resizes_only_when_wide(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.nav-resize")
        .initial(TestRoute::Home)
        .route_with::<HomeScreen>(
            HomeScreen::reg()
                .nav("Home", "icons/home.svg")
                .group("Main"),
        )
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    render_frame(&mut visual);

    let handle = visual
        .debug_bounds("greece-region-resize-left")
        .expect("nav resize handle at Wide");
    assert_eq!(handle.right(), px(200.0));

    let shell = visual.read(workspace_entity);
    shell.update(&mut visual, |shell, cx| {
        assert_eq!(
            shell.resizer_mut().resize_region(Region::Left, px(260.0)),
            Some(px(260.0))
        );
        cx.notify();
    });
    render_frame(&mut visual);
    let layout = visual.read(|cx| cx.global::<LayoutContext>().clone());
    assert_eq!(layout.safe_insets.left, px(260.0));
    let handle = visual
        .debug_bounds("greece-region-resize-left")
        .expect("nav resize handle follows the new width");
    assert_eq!(handle.right(), px(260.0));

    visual.simulate_resize(Size::new(px(400.0), px(800.0)));
    render_frame(&mut visual);
    assert!(visual.debug_bounds("greece-region-resize-left").is_none());
}

#[derive(Default)]
struct BarScreen;

impl Screen for BarScreen {
    type Route = TestRoute;

    fn footing(&mut self, cx: &mut Context<Self>) -> crate::bar::BarContent {
        crate::bar::BarContent::new()
            .center(crate::bar::BarItem::new(cx.new(|_| MarkerPanel)))
            .center_min_width(px(140.0))
            .height(px(32.0))
    }
}

impl Render for BarScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[gpui::test]
fn workspace_renders_screen_footing_and_shell_controls(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.bars")
        .initial(TestRoute::Home)
        .shell_with(|cx| {
            WorkspaceShell::new().region(
                Region::Right,
                Panel::new(cx.new(|_| MarkerPanel)).inline_size(px(180.0)),
            )
        })
        .route_with::<BarScreen>(ScreenReg {
            name: "",
            key: Route::route_key(&TestRoute::Home),
            shell: ShellId::DEFAULT,
            factory: Box::new(|cx| AnyView::from(cx.new(|_| BarScreen))),
            eager: false,
            nav: None,
            route_factory: None,
        })
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    render_frame(&mut visual);

    let layout = visual.read(|cx| cx.global::<LayoutContext>().clone());
    assert_eq!(layout.safe_insets.top, px(0.0));
    assert_eq!(layout.safe_insets.bottom, px(32.0));
    for selector in ["greece-footing", "greece-bar-right-toggle"] {
        assert!(
            visual.debug_bounds(selector).is_some(),
            "missing {selector}"
        );
    }
    assert!(visual.debug_bounds("greece-bar-left-toggle").is_none());
}
struct TitleBarProbe {
    id: &'static str,
    clicks: Rc<Cell<usize>>,
}

impl Render for TitleBarProbe {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let id = self.id;
        let clicks = Rc::clone(&self.clicks);
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .w(px(60.0))
            .h_full()
            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                clicks.set(clicks.get() + 1);
            })
    }
}

#[gpui::test]
fn custom_title_bar_slots_render_and_do_not_drag(cx: &mut TestAppContext) {
    let left_clicks = Rc::new(Cell::new(0));
    let center_clicks = Rc::new(Cell::new(0));
    let right_clicks = Rc::new(Cell::new(0));

    let lc = Rc::clone(&left_clicks);
    let cc = Rc::clone(&center_clicks);
    let rc = Rc::clone(&right_clicks);

    let app = App::new("dev.greece.custom-titlebar-slots")
        .title("Slots Test")
        .initial(TestRoute::Home)
        .shell_with(move |cx| {
            let content = TitleBarContent {
                left: Some(
                    cx.new(|_| TitleBarProbe {
                        id: "tb-left",
                        clicks: lc,
                    })
                    .into(),
                ),
                center: Some(
                    cx.new(|_| TitleBarProbe {
                        id: "tb-center",
                        clicks: cc,
                    })
                    .into(),
                ),
                right: Some(
                    cx.new(|_| TitleBarProbe {
                        id: "tb-right",
                        clicks: rc,
                    })
                    .into(),
                ),
            };
            WorkspaceShell::new().with_title_bar_content(content)
        })
        .route(HomeScreen::reg())
        .route(DetailScreen::reg())
        .route(SettingsScreen::reg());
    boot(cx, app);

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    let platform = visual.platform_window();
    platform.simulate_decorations_change(Decorations::Client {
        tiling: Tiling::default(),
    });
    render_frame(&mut visual);

    let left = visual.debug_bounds("tb-left").expect("left slot");
    let center = visual.debug_bounds("tb-center").expect("center slot");
    let right = visual.debug_bounds("tb-right").expect("right slot");

    assert!(left.right() < center.left(), "left must sit before center");
    assert!(
        center.right() < right.left(),
        "center must sit before right"
    );

    // Clicking custom slots must fire their handler without dragging the window
    for bounds in [left, center, right] {
        visual.simulate_mouse_down(bounds.center(), MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_up(bounds.center(), MouseButton::Left, Modifiers::none());
    }
    assert_eq!(left_clicks.get(), 1);
    assert_eq!(center_clicks.get(), 1);
    assert_eq!(right_clicks.get(), 1);
    assert_eq!(
        platform.window_move_count(),
        0,
        "slot clicks must not trigger window drag"
    );
}
