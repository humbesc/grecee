//! Integration tests for store lookup, dependency order, and session hooks.

use greece_core::gpui::{
    AppContext, Context, Entity, Global, IntoElement, Render, TestAppContext, Window, div,
};
use greece_core::{App, GpuiContextExt, Screen, Store, end_session, init_stores};
use std::any::TypeId;

#[derive(Default)]
struct OrderLog(Vec<&'static str>);

impl Global for OrderLog {}

#[derive(Default, greece_macros::Store)]
struct CounterStore {
    value: usize,
}

#[derive(Default, greece_macros::Store)]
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

#[gpui::test]
fn cx_store_returns_the_same_entity_across_calls(cx: &mut TestAppContext) {
    cx.update(|cx| {
        (CounterStore::store_def().factory)(cx);
    });

    cx.update(|cx| {
        let first = cx.store::<CounterStore>();
        let second = cx.store::<CounterStore>();
        assert_eq!(first, second);
        assert_eq!(first, CounterStore::global(cx));
    });
}

#[gpui::test]
fn end_session_invokes_declared_hooks_without_a_root(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let hooks = init_stores(cx, vec![SessionStore::store_def()]);
        assert_eq!(hooks.len(), 1);
        SessionStore::global(cx).update(cx, |store, _| {
            store.cached.push("cached".to_string());
        });
    });

    cx.update(end_session);

    cx.update(|cx| {
        let store = SessionStore::global(cx);
        assert!(store.read(cx).cleared);
        assert!(store.read(cx).cached.is_empty());
    });
}

#[derive(Clone, Debug, PartialEq, Eq, greece_macros::Route)]
enum TestRoute {
    Home,
}

#[derive(Default, greece_macros::Screen)]
#[screen(route = TestRoute::Home)]
struct HomeScreen;

impl Screen for HomeScreen {
    type Route = TestRoute;
}

impl Render for HomeScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[gpui::test]
fn app_run_subscribes_root_to_session_end(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.store-test")
        .initial(TestRoute::Home)
        .route_with::<HomeScreen>(HomeScreen::screen_reg())
        .store::<SessionStore>();
    cx.update(|cx| app.run_in(cx));
    cx.run_until_parked();

    cx.update(|cx| {
        SessionStore::global(cx).update(cx, |store, _| {
            store.cached.push("cached".to_string());
        });
    });
    cx.update(end_session);

    cx.update(|cx| {
        assert!(SessionStore::global(cx).read(cx).cleared);
    });
}

#[gpui::test]
fn app_run_initializes_each_registered_store_once(cx: &mut TestAppContext) {
    let app = App::new("dev.greece.store-test")
        .initial(TestRoute::Home)
        .route_with::<HomeScreen>(HomeScreen::screen_reg())
        .store::<CounterStore>()
        .store::<CounterStore>();
    cx.update(|cx| app.run_in(cx));
    cx.run_until_parked();

    cx.update(|cx| {
        assert!(cx.has_global::<greece_core::StoreEntity<CounterStore>>());
        assert_eq!(CounterStore::global(cx).read(cx).value, 0);
    });
}

struct FirstStore;
struct SecondStore;
struct ThirdStore;

impl Store for FirstStore {
    fn create(cx: &mut greece_core::gpui::App) -> Entity<Self> {
        cx.global_mut::<OrderLog>().0.push("first");
        cx.new(|_| FirstStore)
    }

    fn install(_cx: &mut greece_core::gpui::App, _entity: Entity<Self>) {}
}

impl Store for SecondStore {
    fn create(cx: &mut greece_core::gpui::App) -> Entity<Self> {
        cx.global_mut::<OrderLog>().0.push("second");
        cx.new(|_| SecondStore)
    }

    fn install(_cx: &mut greece_core::gpui::App, _entity: Entity<Self>) {}

    fn deps() -> Vec<TypeId> {
        vec![TypeId::of::<FirstStore>()]
    }
}

impl Store for ThirdStore {
    fn create(cx: &mut greece_core::gpui::App) -> Entity<Self> {
        cx.global_mut::<OrderLog>().0.push("third");
        cx.new(|_| ThirdStore)
    }

    fn install(_cx: &mut greece_core::gpui::App, _entity: Entity<Self>) {}

    fn deps() -> Vec<TypeId> {
        vec![TypeId::of::<FirstStore>(), TypeId::of::<SecondStore>()]
    }
}

#[gpui::test]
fn app_run_initializes_stores_in_dependency_order(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(OrderLog::default()));
    let app = App::new("dev.greece.store-test")
        .initial(TestRoute::Home)
        .route_with::<HomeScreen>(HomeScreen::screen_reg())
        .store::<ThirdStore>()
        .store::<SecondStore>()
        .store::<FirstStore>();
    cx.update(|cx| app.run_in(cx));
    cx.run_until_parked();

    cx.update(|cx| {
        assert_eq!(
            cx.global::<OrderLog>().0,
            vec!["first", "second", "third"],
            "stores initialize exactly once in dependency order"
        );
    });
}
