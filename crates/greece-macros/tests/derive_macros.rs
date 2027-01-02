//! Self-contained tests for the derive macros.
//!
//! The macros emit code against `greece_core`, which does not yet expose the
//! full runtime API. Aliasing this test crate as `greece_core` lets the
//! generated code compile and run against the minimal stubs below.

extern crate self as greece_core;

use std::any::TypeId;

pub mod shell {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ShellId(&'static str);

    impl ShellId {
        pub const fn from_name(name: &'static str) -> Self {
            Self(name)
        }

        pub const fn name(self) -> &'static str {
            self.0
        }
    }

    impl Default for ShellId {
        fn default() -> Self {
            Self("Workspace")
        }
    }
}

pub mod routing {
    use std::any::{Any, TypeId};
    use std::fmt;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct RouteKey {
        pub type_id: TypeId,
        pub variant_index: usize,
    }

    impl RouteKey {
        pub fn new(type_id: TypeId, variant_index: usize) -> Self {
            Self {
                type_id,
                variant_index,
            }
        }
    }

    pub trait Route: Clone + PartialEq + fmt::Debug + 'static {
        fn route_key(&self) -> RouteKey;
    }

    pub trait RouteRegistration {
        fn route_entries() -> Vec<(RouteKey, &'static str)>
        where
            Self: Sized;

        fn assert_registered(is_registered: impl Fn(RouteKey) -> bool)
        where
            Self: Sized,
        {
            for (key, name) in Self::route_entries() {
                assert!(
                    is_registered(key),
                    "greece: route variant `{}` has no registered screen",
                    name
                );
            }
        }
    }

    pub trait AnyRoute: fmt::Debug + 'static {
        fn route_key(&self) -> RouteKey;
        fn as_any(&self) -> &dyn Any;
        fn into_any(self: Box<Self>) -> Box<dyn Any>;
        fn eq_route(&self, other: &dyn AnyRoute) -> bool;
    }
}

pub mod gpui {
    use std::any::{Any, TypeId};
    use std::cell::{Ref, RefCell};
    use std::collections::HashMap;
    use std::marker::PhantomData;
    use std::rc::Rc;

    pub trait Global: 'static {}

    pub trait Render {}

    pub struct App {
        globals: HashMap<TypeId, Box<dyn Any>>,
    }

    impl App {
        pub fn empty() -> Self {
            Self {
                globals: HashMap::new(),
            }
        }

        pub fn new<S: 'static>(&mut self, build: impl FnOnce(&mut Context<S>) -> S) -> Entity<S> {
            let mut cx = Context {
                _marker: PhantomData,
            };
            Entity {
                inner: Rc::new(RefCell::new(build(&mut cx))),
            }
        }

        pub fn set_global<G: Global>(&mut self, global: G) {
            self.globals.insert(TypeId::of::<G>(), Box::new(global));
        }

        pub fn global<G: Global>(&self) -> &G {
            self.globals
                .get(&TypeId::of::<G>())
                .and_then(|global| global.downcast_ref::<G>())
                .expect("global accessed before it was initialized")
        }
    }

    pub struct Context<T> {
        _marker: PhantomData<T>,
    }

    pub struct Entity<T: 'static> {
        inner: Rc<RefCell<T>>,
    }

    impl<T: 'static> Clone for Entity<T> {
        fn clone(&self) -> Self {
            Self {
                inner: Rc::clone(&self.inner),
            }
        }
    }

    impl<T: 'static> Entity<T> {
        pub fn update<R>(&self, _cx: &mut App, f: impl FnOnce(&mut T, &mut Context<T>) -> R) -> R {
            let mut value = self.inner.borrow_mut();
            let mut cx = Context {
                _marker: PhantomData,
            };
            f(&mut value, &mut cx)
        }

        pub fn read<'a>(&'a self, _cx: &'a App) -> Ref<'a, T> {
            self.inner.borrow()
        }

        pub fn ptr_eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.inner, &other.inner)
        }
    }

    pub struct AnyView(Box<dyn Any>);

    impl AnyView {
        pub fn downcast_ref<T: 'static>(&self) -> Option<&T> {
            self.0.downcast_ref::<T>()
        }
    }

    impl<V: Render + 'static> From<Entity<V>> for AnyView {
        fn from(entity: Entity<V>) -> Self {
            Self(Box::new(entity))
        }
    }
}

pub mod screen {
    use crate::gpui::{AnyView, App};
    use crate::routing::RouteKey;
    use crate::shell::ShellId;

    pub struct ScreenReg {
        pub name: &'static str,
        pub key: RouteKey,
        pub shell: ShellId,
        pub factory: Box<dyn Fn(&mut App) -> AnyView>,
        pub eager: bool,
        pub nav: Option<()>,
        pub route_factory:
            Option<std::sync::Arc<dyn Fn() -> Box<dyn crate::routing::AnyRoute> + 'static>>,
    }
}

pub mod store {
    use std::any::TypeId;

    use crate::gpui::{App, Entity};

    pub struct StoreDef {
        pub type_id: TypeId,
        pub deps: Vec<TypeId>,
        pub factory: Box<dyn Fn(&mut App)>,
        pub on_session_end: Option<Box<dyn Fn(&mut App)>>,
        pub persist: Option<()>,
    }

    pub trait Store: Sized + 'static {
        fn create(cx: &mut App) -> Entity<Self>;

        fn install(cx: &mut App, entity: Entity<Self>);

        fn deps() -> Vec<TypeId> {
            Vec::new()
        }

        fn has_session_end_hook() -> bool {
            false
        }

        fn on_session_end(_cx: &mut App) {}

        fn store_def() -> StoreDef {
            StoreDef {
                type_id: TypeId::of::<Self>(),
                deps: Self::deps(),
                factory: Box::new(|cx| {
                    init_store::<Self>(cx);
                }),
                on_session_end: if Self::has_session_end_hook() {
                    Some(Box::new(Self::on_session_end))
                } else {
                    None
                },
                persist: None,
            }
        }
    }

    pub fn init_store<S: Store>(cx: &mut App) -> Entity<S> {
        let entity = S::create(cx);
        S::install(cx, entity.clone());
        entity
    }
}

// ---------------------------------------------------------------------------
// Route
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, greece_macros::Route)]
enum AppRoute {
    Home,
    #[route(shell = "Fullscreen")]
    NowPlaying,
    Detail {
        id: u64,
    },
    Settings,
}

#[test]
fn route_keys_use_type_id_and_variant_index() {
    let home = AppRoute::Home.key();
    assert_eq!(home.type_id, TypeId::of::<AppRoute>());
    assert_eq!(home.variant_index, 0);
    assert_eq!(AppRoute::NowPlaying.key().variant_index, 1);
    assert_eq!(AppRoute::Detail { id: 9 }.key().variant_index, 2);
    assert_ne!(home, AppRoute::NowPlaying.key());
}

#[test]
fn route_shell_attributes_map_to_shell_ids() {
    use greece_core::shell::ShellId;

    assert_eq!(AppRoute::Home.shell(), ShellId::default());
    assert_eq!(AppRoute::Detail { id: 1 }.shell(), ShellId::default());
    assert_eq!(AppRoute::NowPlaying.shell().name(), "Fullscreen");
}

#[test]
fn any_route_erases_and_restores_the_route_value() {
    use greece_core::routing::AnyRoute;

    let route: Box<dyn AnyRoute> = Box::new(AppRoute::NowPlaying);
    assert_eq!(route.route_key(), AppRoute::NowPlaying.key());
    assert_eq!(AppRoute::NowPlaying.shell().name(), "Fullscreen");
    assert!(route.as_any().is::<AppRoute>());

    let any = route.into_any();
    assert_eq!(
        any.downcast::<AppRoute>().expect("route type"),
        Box::new(AppRoute::NowPlaying)
    );
}

#[test]
fn any_route_equality_uses_concrete_type_and_value() {
    use greece_core::routing::AnyRoute;

    let first: Box<dyn AnyRoute> = Box::new(AppRoute::Detail { id: 1 });
    let same: Box<dyn AnyRoute> = Box::new(AppRoute::Detail { id: 1 });
    let different: Box<dyn AnyRoute> = Box::new(AppRoute::Detail { id: 2 });
    let other_variant: Box<dyn AnyRoute> = Box::new(AppRoute::Home);

    assert!(first.eq_route(same.as_ref()));
    assert!(!first.eq_route(different.as_ref()));
    assert!(!first.eq_route(other_variant.as_ref()));
}

#[test]
fn route_registration_trait_exposes_variant_entries_and_assertion() {
    use greece_core::routing::RouteRegistration;

    let entries = <AppRoute as RouteRegistration>::route_entries();
    assert_eq!(entries.len(), 4);
    assert_eq!(entries[1].1, "AppRoute::NowPlaying");

    let panic = std::panic::catch_unwind(|| {
        <AppRoute as RouteRegistration>::assert_registered(|key| key.variant_index != 1);
    })
    .expect_err("missing registration should panic");

    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("");
    assert!(
        message.contains("AppRoute::NowPlaying"),
        "panic should name the missing variant, got: {message}"
    );
}

#[test]
fn route_entries_cover_every_variant_in_order() {
    let entries = AppRoute::route_entries();
    let names: Vec<_> = entries.iter().map(|(_, name)| *name).collect();
    assert_eq!(
        names,
        vec![
            "AppRoute::Home",
            "AppRoute::NowPlaying",
            "AppRoute::Detail",
            "AppRoute::Settings",
        ]
    );
    assert_eq!(AppRoute::route_keys().len(), 4);
}

#[test]
fn route_assertion_succeeds_when_every_variant_is_registered() {
    AppRoute::assert_registered(|_| true);
}

#[test]
fn route_assertion_panics_with_the_missing_variant_name() {
    let panic = std::panic::catch_unwind(|| {
        AppRoute::assert_registered(|key| key.variant_index != 1);
    })
    .expect_err("missing registration should panic");

    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("");
    assert!(
        message.contains("AppRoute::NowPlaying"),
        "panic should name the missing variant, got: {message}"
    );
}

// ---------------------------------------------------------------------------
// Screen
// ---------------------------------------------------------------------------

#[derive(Default, greece_macros::Screen)]
#[screen(route = AppRoute::Home)]
struct RegisteredHomeScreen;

impl greece_core::gpui::Render for RegisteredHomeScreen {}

#[derive(Default, greece_macros::Screen)]
#[screen(route = AppRoute::NowPlaying, shell = "Custom", eager = true)]
struct FullscreenScreen;

impl greece_core::gpui::Render for FullscreenScreen {}

#[derive(Default, greece_macros::Screen)]
#[screen(route = AppRoute::NowPlaying)]
struct InheritedShellScreen;

impl greece_core::gpui::Render for InheritedShellScreen {}

#[derive(greece_macros::Screen)]
#[screen(route = AppRoute::Settings, init = "CustomScreen::new")]
struct CustomScreen {
    value: u8,
}

impl CustomScreen {
    fn new(_cx: &mut greece_core::gpui::App) -> Self {
        Self { value: 42 }
    }
}

impl greece_core::gpui::Render for CustomScreen {}

#[test]
fn screen_reg_uses_route_key_and_default_shell() {
    use greece_core::shell::ShellId;

    let reg = RegisteredHomeScreen::screen_reg();
    assert_eq!(reg.key, AppRoute::Home.key());
    assert_eq!(reg.shell, ShellId::default());
    assert!(!reg.eager);
}

#[test]
fn screen_reg_honors_shell_and_eager_attributes() {
    let reg = FullscreenScreen::screen_reg();
    assert_eq!(reg.key, AppRoute::NowPlaying.key());
    assert_eq!(reg.shell.name(), "Custom");
    assert!(reg.eager);
}

#[test]
fn screen_reg_inherits_the_route_shell_when_not_overridden() {
    let reg = InheritedShellScreen::screen_reg();
    assert_eq!(reg.key, AppRoute::NowPlaying.key());
    assert_eq!(reg.shell.name(), "Fullscreen");
    assert!(!reg.eager);
}

#[test]
fn screen_factory_creates_an_any_view_entity() {
    use greece_core::gpui::{App, Entity};

    let mut app = App::empty();
    let view = (RegisteredHomeScreen::screen_reg().factory)(&mut app);
    assert!(
        view.downcast_ref::<Entity<RegisteredHomeScreen>>()
            .is_some()
    );
}

#[test]
fn screen_factory_can_use_a_custom_constructor() {
    use greece_core::gpui::{App, Entity};

    let mut app = App::empty();
    let view = (CustomScreen::screen_reg().factory)(&mut app);
    let entity = view
        .downcast_ref::<Entity<CustomScreen>>()
        .expect("custom screen entity");
    assert_eq!(entity.read(&app).value, 42);
}

// ---------------------------------------------------------------------------
// Store
// ---------------------------------------------------------------------------

#[derive(Default, greece_macros::Store)]
struct PlayerStore {
    playing: bool,
    track: Option<String>,
}

#[derive(Default, greece_macros::Store)]
#[greece(on_session_end = "clear")]
struct LibraryStore {
    items: Vec<String>,
    cleared: bool,
}

impl LibraryStore {
    fn clear(&mut self, _cx: &mut greece_core::gpui::Context<Self>) {
        self.items.clear();
        self.cleared = true;
    }
}

#[derive(greece_macros::Store)]
#[greece(init = "InjectedStore::new")]
struct InjectedStore {
    value: usize,
}

impl InjectedStore {
    fn new(cx: &mut greece_core::gpui::Context<Self>) -> Self {
        let _ = cx;
        Self { value: 7 }
    }
}

#[test]
fn store_global_returns_one_registered_entity() {
    use greece_core::gpui::App;
    use greece_core::store::Store;

    let mut app = App::empty();
    let def = PlayerStore::store_def();
    assert_eq!(def.type_id, TypeId::of::<PlayerStore>());
    assert!(def.deps.is_empty());
    assert!(def.on_session_end.is_none());
    (def.factory)(&mut app);

    let first = PlayerStore::global(&app);
    let second = PlayerStore::global(&app);
    assert!(first.ptr_eq(&second));
    assert!(!first.read(&app).playing);

    let wrapper = __GreeceStoreGlobal_PlayerStore {
        entity: first.clone(),
    };
    assert!(wrapper.entity.ptr_eq(&second));
}

#[test]
fn store_update_global_mutates_the_registered_entity() {
    use greece_core::gpui::App;
    use greece_core::store::Store;

    let mut app = App::empty();
    (PlayerStore::store_def().factory)(&mut app);

    PlayerStore::update_global(&mut app, |store, _cx| {
        store.playing = true;
        store.track = Some(" track ".to_string());
    });

    let store = PlayerStore::global(&app);
    let store = store.read(&app);
    assert!(store.playing);
    assert_eq!(store.track.as_deref(), Some(" track "));
}

#[test]
fn store_session_end_hook_runs_only_when_declared() {
    use greece_core::gpui::App;
    use greece_core::store::Store;

    let mut app = App::empty();
    let def = LibraryStore::store_def();
    (def.factory)(&mut app);
    LibraryStore::update_global(&mut app, |store, _cx| {
        store.items.push("cached".to_string());
    });

    let hook = def.on_session_end.expect("declared session-end hook");
    hook(&mut app);

    let store = LibraryStore::global(&app);
    let store = store.read(&app);
    assert!(store.cleared);
    assert!(store.items.is_empty());
}

#[test]
fn store_can_use_a_custom_constructor() {
    use greece_core::gpui::App;
    use greece_core::store::Store;

    let mut app = App::empty();
    let def = InjectedStore::store_def();
    (def.factory)(&mut app);

    let store = InjectedStore::global(&app);
    assert_eq!(store.read(&app).value, 7);
}
