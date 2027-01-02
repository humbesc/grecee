//! End-to-end coverage for the `greece` facade.
//!
//! Boots a real app into `gpui::TestAppContext`, then exercises navigation,
//! screen lifecycle, store reads, toast pushes, dialogs, Fluent lookup, theme
//! cross-fades, and content-area Room changes.

use greece::core::routing::Router;
use greece::gpui::TestBackgroundExecutorExt as _;
use greece::gpui::{
    App as GpuiApp, AppContext, Context, Entity, Global, IntoElement, Modifiers, MouseButton,
    ParentElement, Pixels, Render, TestAppContext, VisualTestContext, Window, div, px,
};
use greece::{
    Breakpoints, GpuiContextExt, LayoutContext, Overlay, Panel, Region, Room, Root, Screen,
    ShellId, Theme, ThemeContextExt, Toast, WorkspaceShell,
};

#[derive(Clone, Debug, PartialEq, Eq, greece::macros::Route)]
enum TestRoute {
    Home,
    Detail,
}

#[derive(Default, greece::macros::Screen)]
#[screen(route = TestRoute::Home)]
struct HomeScreen {
    init_calls: usize,
    active_calls: usize,
    inactive_calls: usize,
    rendered_room: Option<Room>,
    rendered_content_width: Option<Pixels>,
}

impl Screen for HomeScreen {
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
}

impl Render for HomeScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let layout = cx.layout();
        self.rendered_room = Some(layout.room);
        self.rendered_content_width = Some(layout.content_width);
        div().child("Home")
    }
}

#[derive(Default, greece::macros::Screen)]
#[screen(route = TestRoute::Detail)]
struct DetailScreen {
    init_calls: usize,
    active_calls: usize,
    inactive_calls: usize,
}

impl Screen for DetailScreen {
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
}

impl Render for DetailScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("Detail")
    }
}

#[derive(Default, greece::macros::Store)]
struct CounterStore {
    value: usize,
}

#[derive(Default, greece::macros::Store)]
#[greece(on_session_end = "clear")]
struct SessionStore {
    cached: Vec<String>,
    cleared: bool,
}

impl SessionStore {
    fn clear(&mut self, _cx: &mut Context<Self>) {
        self.cached.clear();
        self.cleared = true;
    }
}

struct TestDialog {
    open: bool,
}

impl Render for TestDialog {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("Dialog")
    }
}

impl Overlay for TestDialog {
    fn open(&self, _window: &Window, _cx: &GpuiApp) -> bool {
        self.open
    }
}

struct DialogSlot(Entity<TestDialog>);

impl Global for DialogSlot {}

struct PanelView;

impl Render for PanelView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("Panel")
    }
}

fn home(cx: &GpuiApp) -> Entity<HomeScreen> {
    Root::global(cx)
        .read(cx)
        .screen_entity::<HomeScreen>(TestRoute::Home.key())
        .expect("home screen created")
}

fn detail(cx: &GpuiApp) -> Entity<DetailScreen> {
    Root::global(cx)
        .read(cx)
        .screen_entity::<DetailScreen>(TestRoute::Detail.key())
        .expect("detail screen created")
}

fn draw(visual: &mut VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    visual.run_until_parked();
}

/// Draws until the nav width spring rests. The spring reads gpui's clock, so advance it.
fn settle(visual: &mut VisualTestContext) {
    for _ in 0..150 {
        visual.executor().advance_clock(std::time::Duration::from_millis(30));
        draw(visual);
    }
}

fn layout(visual: &mut VisualTestContext) -> LayoutContext {
    visual.read(|cx| cx.global::<LayoutContext>().clone())
}

#[gpui::test]
fn facade_nav_bar_renders_from_screen_metadata(cx: &mut TestAppContext) {
    let app = greece::App::new("dev.greece.nav-e2e")
        .storage("default", greece::MemoryStorage::default())
        .initial(TestRoute::Home)
        .route_with::<HomeScreen>(HomeScreen::screen_reg().nav("Home", "icons/home.svg"))
        .route_with::<DetailScreen>(DetailScreen::screen_reg().nav("Detail", "icons/detail.svg"));
    cx.update(|cx| app.run_in(cx));
    cx.run_until_parked();

    let window = cx.windows()[0];
    let mut visual = VisualTestContext::from_window(window, cx);
    draw(&mut visual);

    let initial = layout(&mut visual);
    assert_eq!(initial.app_width, greece::AppWidth::Wide);
    assert_eq!(initial.safe_insets.left, px(200.0));
    assert!(visual.debug_bounds("greece-nav-item-0").is_some());
    assert!(visual.debug_bounds("greece-nav-item-1").is_some());

    visual.simulate_resize(greece::gpui::Size::new(px(400.0), px(640.0)));
    draw(&mut visual);
    let narrow = layout(&mut visual);
    assert_eq!(narrow.app_width, greece::AppWidth::Narrow);
    assert_eq!(narrow.safe_insets.left, px(64.0));
    assert_eq!(narrow.content_width, px(336.0));

    let rail = visual
        .debug_bounds("greece-nav-region")
        .expect("collapsed nav rail");
    assert_eq!(rail.size.width, px(64.0));
    let rail_center = rail.center();

    let outside = greece::gpui::point(px(350.0), rail_center.y);
    visual.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.dispatch_mouse_move(outside, cx);
    });
    draw(&mut visual);
    draw(&mut visual);

    visual.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.dispatch_mouse_move(rail_center, cx);
    });
    draw(&mut visual);
    draw(&mut visual);
    let hovered = layout(&mut visual);
    assert_eq!(hovered.safe_insets.left, px(64.0));
    assert_eq!(hovered.content_width, px(336.0));
    assert!(
        visual.debug_bounds("greece-nav-expanded-overlay").is_some(),
        "expanded nav overlay should be rendered"
    );

    visual.simulate_mouse_move(outside, None, Modifiers::none());
    draw(&mut visual);
    draw(&mut visual);
    settle(&mut visual);
    let restored = layout(&mut visual);
    assert_eq!(restored.safe_insets.left, px(64.0));
    assert_eq!(restored.content_width, px(336.0));
    assert_eq!(
        visual
            .debug_bounds("greece-nav-bar")
            .expect("collapsed nav rail")
            .size
            .width,
        px(64.0)
    );

    let detail_nav = visual
        .debug_bounds("greece-nav-item-1")
        .expect("detail nav item");
    let point = detail_nav.center();
    visual.simulate_mouse_move(point, None, Modifiers::none());
    visual.simulate_mouse_down(point, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_up(point, MouseButton::Left, Modifiers::none());
    visual.run_until_parked_with_frame();
    assert_eq!(
        visual.read(|cx| Router::read(cx).current_key()),
        Some(TestRoute::Detail.key())
    );
}

#[gpui::test]
fn facade_app_boots_and_wires_navigation_stores_toasts_and_layout(cx: &mut TestAppContext) {
    let ftl_dir = std::env::temp_dir().join(format!(
        "greece-e2e-ftl-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&ftl_dir);
    std::fs::create_dir_all(&ftl_dir).unwrap();
    std::fs::write(
        ftl_dir.join("en-US.ftl"),
        "e2e-app-greeting = Hello from the app, { $name }!\n",
    )
    .unwrap();

    let app = greece::App::new("dev.greece.e2e")
        .storage("default", greece::MemoryStorage::default())
        .title("End to End")
        .min_size(greece::gpui::Size::new(px(320.0), px(240.0)))
        .initial(TestRoute::Home)
        .shell_with(|cx| {
            let panel = cx.new(|_| PanelView);
            WorkspaceShell::new().region(Region::Left, Panel::new(panel).inline_size(px(240.0)))
        })
        .route_with::<HomeScreen>(HomeScreen::screen_reg())
        .route_with::<DetailScreen>(DetailScreen::screen_reg())
        .dialog(|cx| {
            let dialog = cx.new(|_| TestDialog { open: false });
            cx.set_global(DialogSlot(dialog.clone()));
            dialog
        })
        .store::<CounterStore>()
        .store::<SessionStore>()
        .ftl_dir(&ftl_dir)
        .theme(|cx| Theme::light().register(cx));
    cx.update(|cx| app.run_in(cx));
    cx.run_until_parked();

    // Boot: one window, router at the initial route, lazy screen policy.
    assert_eq!(cx.windows().len(), 1);
    let window = cx.windows().into_iter().next().expect("app window");
    let mut visual = VisualTestContext::from_window(window, cx);

    cx.update(|cx| {
        assert_eq!(Router::read(cx).current_key(), Some(TestRoute::Home.key()));
        let root = Root::global(cx);
        let root = root.read(cx);
        assert_eq!(root.active_shell(), ShellId::DEFAULT);
        assert!(root.has_shell(&ShellId::DEFAULT));
        assert_eq!(root.active_screen(), Some(TestRoute::Home.key()));
        assert!(
            root.screen_view(TestRoute::Detail.key()).is_none(),
            "detail screen must be lazy"
        );
    });

    let (init_calls, active_calls, inactive_calls) = cx.update(|cx| {
        let home = home(cx);
        let home = home.read(cx);
        (home.init_calls, home.active_calls, home.inactive_calls)
    });
    assert_eq!((init_calls, active_calls, inactive_calls), (1, 1, 0));

    // App::ftl_dir feeds the same resolver as the framework strings.
    assert_eq!(
        greece::t!("e2e-app-greeting", name = "Ada"),
        "Hello from the app, Ada!"
    );
    assert_eq!(greece::t!("greece-ok"), "OK");

    // Store reads return one registered entity.
    cx.update(|cx| {
        let first = cx.store::<CounterStore>();
        let second = cx.store::<CounterStore>();
        assert_eq!(first, second);
        first.update(cx, |store, _| store.value = 41);
        assert_eq!(second.read(cx).value, 41);
    });

    // Toast pushes go through the global handle.
    cx.update(|cx| {
        cx.toasts().push(Toast::new("Saved"), cx);
    });
    let toasts = cx.update(|cx| Root::global(cx).read(cx).toasts());
    let toast_messages = cx.update(|cx| {
        let stack = toasts.read(cx);
        stack
            .toasts()
            .map(|toast| toast.message.to_string())
            .collect::<Vec<_>>()
    });
    assert_eq!(toast_messages, vec!["Saved".to_string()]);

    // Theme switching uses the motion-backed cross-fade driver.
    cx.update(|cx| {
        greece::set_theme(Theme::dark(), cx);
        assert_eq!(cx.theme_generation(), 1);
        assert_eq!(cx.theme(), &Theme::dark());
        let crossfade = cx.theme_crossfade().expect("cross-fade recorded");
        assert_eq!(crossfade.from, Theme::light());
        assert!(cx.theme_crossfade_opacity() >= 0.0);
        assert!(cx.theme_crossfade_opacity() <= 1.0);

        greece::set_reduce_motion(cx, true);
        assert_eq!(cx.theme_crossfade_opacity(), 1.0);
        greece::set_reduce_motion(cx, false);
    });

    // Dialogs mount while open and keep one grace frame after closing.
    let dialog = cx.update(|cx| cx.global::<DialogSlot>().0.clone());
    assert!(!cx.update(|cx| {
        Root::global(cx)
            .read(cx)
            .is_dialog_mounted(dialog.entity_id())
    }));

    cx.update(|cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.open = true;
            cx.notify();
        });
    });
    cx.update(|cx| Root::global(cx).update(cx, |_, cx| cx.notify()));
    draw(&mut visual);
    assert!(cx.update(|cx| {
        Root::global(cx)
            .read(cx)
            .is_dialog_mounted(dialog.entity_id())
    }));

    cx.update(|cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.open = false;
            cx.notify();
        });
    });
    cx.update(|cx| Root::global(cx).update(cx, |_, cx| cx.notify()));
    draw(&mut visual);
    assert!(
        cx.update(|cx| Root::global(cx)
            .read(cx)
            .is_dialog_mounted(dialog.entity_id())),
        "dialog stays mounted for one grace frame"
    );

    cx.update(|cx| Root::global(cx).update(cx, |_, cx| cx.notify()));
    draw(&mut visual);
    assert!(!cx.update(|cx| {
        Root::global(cx)
            .read(cx)
            .is_dialog_mounted(dialog.entity_id())
    }));

    // LayoutContext is published by the shell and screens see content width.
    draw(&mut visual);
    let initial_layout = layout(&mut visual);
    let viewport = visual.update(|window, _| window.viewport_size());
    assert_eq!(
        initial_layout.content_width,
        viewport.width - px(240.0),
        "the left panel is subtracted from the content area"
    );
    assert_eq!(initial_layout.safe_insets.left, px(240.0));
    assert_eq!(
        initial_layout.room,
        Room::from_width(
            initial_layout.content_width.as_f32(),
            &Breakpoints::default()
        )
    );
    let (rendered_room, rendered_width) = visual.read(|cx| {
        let home = home(cx);
        let home = home.read(cx);
        (home.rendered_room, home.rendered_content_width)
    });
    assert_eq!(rendered_room, Some(initial_layout.room));
    assert_eq!(rendered_width, Some(initial_layout.content_width));

    visual.simulate_resize(greece::gpui::Size::new(px(720.0), px(640.0)));
    cx.update(|cx| home(cx).update(cx, |_, cx| cx.notify()));
    draw(&mut visual);
    let regular = layout(&mut visual);
    assert_eq!(regular.content_width, px(480.0));
    assert_eq!(regular.safe_insets.left, px(240.0));
    assert_eq!(regular.room, Room::Regular);
    assert_eq!(
        visual.read(|cx| home(cx).read(cx).rendered_room),
        Some(Room::Regular)
    );

    visual.simulate_resize(greece::gpui::Size::new(px(400.0), px(640.0)));
    cx.update(|cx| home(cx).update(cx, |_, cx| cx.notify()));
    draw(&mut visual);
    let narrow = layout(&mut visual);
    assert_eq!(narrow.content_width, px(400.0));
    assert_eq!(narrow.safe_insets.left, px(0.0));
    assert_eq!(narrow.room, Room::Narrow);
    assert_eq!(
        visual.read(|cx| home(cx).read(cx).rendered_room),
        Some(Room::Narrow)
    );

    // Navigation is lazy, drives lifecycle, and supports back/forward.
    cx.update(|cx| {
        greece::navigate(TestRoute::Detail, cx);
    });
    cx.run_until_parked();

    let detail_entity_id = cx.update(|cx| {
        assert_eq!(
            Router::read(cx).current_key(),
            Some(TestRoute::Detail.key())
        );
        assert_eq!(home(cx).read(cx).inactive_calls, 1);
        let detail = detail(cx);
        let detail_ref = detail.read(cx);
        assert_eq!(detail_ref.init_calls, 1);
        assert_eq!(detail_ref.active_calls, 1);
        detail.entity_id()
    });

    cx.update(|cx| {
        greece::back(cx);
    });
    cx.update(|cx| {
        assert_eq!(Router::read(cx).current_key(), Some(TestRoute::Home.key()));
        assert_eq!(home(cx).read(cx).active_calls, 2);
        assert_eq!(detail(cx).read(cx).inactive_calls, 1);
    });

    cx.update(|cx| {
        greece::forward(cx);
    });
    cx.update(|cx| {
        let detail = detail(cx);
        assert_eq!(detail.entity_id(), detail_entity_id, "screen is reused");
        let detail_ref = detail.read(cx);
        assert_eq!(detail_ref.init_calls, 1, "lazy screen is created once");
        assert_eq!(detail_ref.active_calls, 2);
    });

    // Session end reaches the store hooks through the root subscription.
    cx.update(|cx| {
        SessionStore::global(cx).update(cx, |store, _| {
            store.cached.push("cached".to_string());
        });
    });
    cx.update(greece::end_session);
    cx.update(|cx| {
        let store = SessionStore::global(cx);
        let store = store.read(cx);
        assert!(store.cleared);
        assert!(store.cached.is_empty());
    });

    let _ = std::fs::remove_dir_all(&ftl_dir);
}

#[allow(deprecated)]
#[gpui::test]
fn facade_exposes_shell_registration_aliases(cx: &mut TestAppContext) {
    let app = greece::App::new("dev.greece.e2e-aliases")
        .storage("default", greece::MemoryStorage::default())
        .initial(TestRoute::Home)
        .register_shell(WorkspaceShell::new())
        .register_shell_with(|_| greece::FullscreenShell::new())
        .register_shell_named("FacadeNamed", greece::FullscreenShell::new())
        .register_shell_named_with("FacadeFactoryNamed", |_| WorkspaceShell::new())
        .route_with::<HomeScreen>(HomeScreen::screen_reg())
        .route_with::<DetailScreen>(DetailScreen::screen_reg());
    cx.update(|cx| app.run_in(cx));
    cx.run_until_parked();

    cx.update(|cx| {
        let root = Root::global(cx);
        let root = root.read(cx);
        for id in [
            ShellId::DEFAULT,
            ShellId::from_static("Fullscreen"),
            ShellId::from_static("FacadeNamed"),
            ShellId::from_static("FacadeFactoryNamed"),
        ] {
            assert!(root.has_shell(&id), "missing shell {id:?}");
        }
    });
}
