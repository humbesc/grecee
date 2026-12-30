use super::*;
use crate::routing::{self, AnyRoute, Route, RouteKey, RouteRegistration, Router};
use crate::screen::{Screen, ScreenReg};
use crate::shell::{FullscreenShell, ShellId, WorkspaceShell};
use gpui::{AnyView, Context, Entity, IntoElement, Render, TestAppContext, Window, div, px, size};
use std::any::Any;
use std::collections::HashSet;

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
