//! Screen lifecycle and registration.
//!
//! A [`Screen`] is the page-sized entity a route renders. Screens are created
//! lazily on first navigation by default, kept alive for the rest of the
//! application, and notified when navigation arrives at or leaves them.
//!
//! `#[derive(Screen)]` produces a [`ScreenReg`] whose `factory` builds an
//! [`AnyView`]. The registry is type-erased; callers that want the framework to
//! invoke lifecycle methods also register the concrete screen type with
//! [`App::route_with`](crate::App::route_with), which wraps the generated
//! `AnyView` in a [`ScreenHandle`].

use crate::nav::{NavIcon, NavMetadata, RouteFactory};
use crate::routing::{Route, RouteKey};
use crate::shell::{RegionOverrides, ShellId};
use gpui::{
    AnyElement, AnyView, App, Bounds, Context, Element, ElementId, Entity, EntityId,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Render, SharedString,
    Window,
};
use greece_ui::ui_memory::UiScope;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

thread_local! {
    static SCREEN_NAMES: RefCell<HashMap<EntityId, SharedString>> = RefCell::new(HashMap::new());
}

/// Remembers that `view` shows the screen called `name`, so the shell's
/// content slot can key its scroll position per screen (8.7). Main thread only.
pub(crate) fn name_screen_view(view: &AnyView, name: &str) {
    SCREEN_NAMES.with(|names| {
        names
            .borrow_mut()
            .insert(view.entity_id(), SharedString::from(name.to_owned()));
    });
}

/// Forgets the name of a dropped screen view.
pub(crate) fn forget_screen_view(view: &AnyView) {
    SCREEN_NAMES.with(|names| {
        names.borrow_mut().remove(&view.entity_id());
    });
}

/// The screen name `view` was registered with, if any.
pub(crate) fn screen_view_name(view: &AnyView) -> Option<SharedString> {
    SCREEN_NAMES.with(|names| names.borrow().get(&view.entity_id()).cloned())
}

/// A screen's view drawn inside that screen's [`UiScope`].
///
/// A component reads the scope in its constructor, which runs while the screen
/// renders. GPUI renders a child view during the parent's layout, so the scope
/// is held across the child's whole layout, prepaint and paint. Each screen has
/// its own wrapper, so a transition cannot leak one name into the other (6.4).
pub(crate) struct ScreenScope {
    name: Rc<str>,
    view: AnyView,
}

impl ScreenScope {
    pub(crate) fn new(name: &str, view: AnyView) -> Self {
        Self {
            name: Rc::from(name),
            view,
        }
    }
}

impl Render for ScreenScope {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Scoped {
            name: self.name.clone(),
            child: self.view.clone().into_any_element(),
        }
    }
}

struct Scoped {
    name: Rc<str>,
    child: AnyElement,
}

impl Element for Scoped {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let _scope = UiScope::enter(&self.name);
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _state: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let _scope = UiScope::enter(&self.name);
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _state: &mut (),
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let _scope = UiScope::enter(&self.name);
        self.child.paint(window, cx);
    }
}

/// A route's renderable screen entity.
///
/// All lifecycle methods have default no-op bodies except [`Screen::loading`],
/// which defaults to `false`.
pub trait Screen: Render {
    /// The route enum this screen belongs to.
    type Route: Route;

    /// Called once after the entity is created.
    fn init(&mut self, cx: &mut Context<Self>) {
        let _ = cx;
    }

    /// Called every time navigation arrives at this screen.
    fn set_active(&mut self, cx: &mut Context<Self>) {
        let _ = cx;
    }

    /// Called when navigation leaves this screen.
    fn set_inactive(&mut self, cx: &mut Context<Self>) {
        let _ = cx;
    }

    /// Whether this screen is currently loading data.
    ///
    /// A reload request is ignored while this returns `true`.
    fn loading(&self, cx: &App) -> bool {
        let _ = cx;
        false
    }

    /// Drops cached data and re-fetches it.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let _ = cx;
    }

    /// Declares per-screen overrides for shell region defaults.
    ///
    /// The framework calls this exactly once, immediately after
    /// [`Screen::init`], when the screen is first created. The returned
    /// overrides are cached by route key and re-applied whenever navigation
    /// returns to this screen. Create panel entities with `cx.new` here; they
    /// stay alive with the screen and are reused on later visits.
    ///
    /// The default inherits every shell-level region default.
    fn shell_regions(&mut self, cx: &mut Context<Self>) -> RegionOverrides {
        let _ = cx;
        RegionOverrides::new()
    }

    /// Declares the screen's footing content: the action row at the bottom of
    /// the shell.
    ///
    /// Called once, immediately after [`Screen::shell_regions`], when the
    /// screen is first created. The result is cached for later visits.
    fn footing(&mut self, cx: &mut Context<Self>) -> crate::bar::BarContent {
        let _ = cx;
        crate::bar::BarContent::new()
    }
}

/// Type-erased registration for one route's screen.
///
/// The shape matches the code generated by `#[derive(Screen)]`.
pub struct ScreenReg {
    /// Stable name of the screen: `"<module>::Enum::Variant"`, or the
    /// `#[screen(id = "..")]` value. Keys saved UI facts (scroll, tabs), so it
    /// must be unique and must not change between builds. Not the [`RouteKey`],
    /// whose `TypeId` changes with every compilation.
    pub name: &'static str,
    /// Stable key of the route variant this screen renders.
    pub key: RouteKey,
    /// Shell the screen should activate.
    pub shell: ShellId,
    /// Creates the screen's GPUI entity on demand.
    pub factory: Box<dyn Fn(&mut App) -> AnyView>,
    /// Create the screen at startup instead of on first navigation.
    pub eager: bool,
    /// Optional navigation metadata for the default workspace nav bar.
    pub nav: Option<NavMetadata>,
    /// Creates a route value for nav-driven navigation.
    ///
    /// `#[derive(Screen)]` fills this automatically. Manual registrations can
    /// leave it as `None`; the entry still renders, but navigation is a no-op.
    pub route_factory: Option<RouteFactory>,
}

impl ScreenReg {
    /// Creates a lazy registration.
    pub fn new(
        key: RouteKey,
        shell: ShellId,
        factory: impl Fn(&mut App) -> AnyView + 'static,
    ) -> Self {
        Self {
            name: "",
            key,
            shell,
            factory: Box::new(factory),
            eager: false,
            nav: None,
            route_factory: None,
        }
    }

    /// Sets the stable screen name used to save UI facts.
    pub fn name(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }

    /// Marks this screen as eagerly created.
    pub fn eager(mut self, eager: bool) -> Self {
        self.eager = eager;
        self
    }

    /// Attaches navigation metadata for the default workspace nav bar.
    pub fn nav(mut self, label: impl Into<gpui::SharedString>, icon: impl Into<NavIcon>) -> Self {
        let group = self.nav.take().and_then(|nav| nav.group);
        self.nav = Some(NavMetadata {
            label: label.into(),
            icon: icon.into(),
            group,
        });
        self
    }

    /// Assigns the navigation entry to a group.
    ///
    /// This is normally chained after [`ScreenReg::nav`]. Calling it first is
    /// also allowed; the following `nav` call keeps the group.
    pub fn group(mut self, group: impl Into<gpui::SharedString>) -> Self {
        let metadata = self.nav.get_or_insert_with(|| NavMetadata {
            label: gpui::SharedString::default(),
            icon: NavIcon::Path(gpui::SharedString::default()),
            group: None,
        });
        metadata.group = Some(group.into());
        self
    }

    /// Sets the route factory used when the nav entry is activated.
    pub fn route_factory(mut self, factory: RouteFactory) -> Self {
        self.route_factory = Some(factory);
        self
    }
}

/// Declares [`ScreenLifecycle`] and its [`ScreenHandle`] implementation from
/// one list, so a new [`Screen`] hook needs one line here and no second copy.
macro_rules! screen_lifecycle {
    (
        update { $( $(#[$udoc:meta])* $uname:ident -> $uret:ty; )* }
        read { $( $(#[$rdoc:meta])* $rname:ident -> $rret:ty; )* }
    ) => {
        /// Object-safe lifecycle operations used by the root entity.
        ///
        /// This is the type-erased counterpart of [`Screen`], generated from
        /// the same hook list as its [`ScreenHandle`] implementation.
        /// Applications normally obtain one through [`ScreenHandle`] rather
        /// than implementing it directly.
        pub trait ScreenLifecycle {
            $( $(#[$udoc])* fn $uname(&mut self, cx: &mut App) -> $uret; )*
            $( $(#[$rdoc])* fn $rname(&self, cx: &App) -> $rret; )*
        }

        impl<S: Screen> ScreenLifecycle for ScreenHandle<S> {
            $( fn $uname(&mut self, cx: &mut App) -> $uret {
                self.entity.update(cx, |screen, cx| screen.$uname(cx))
            } )*
            $( fn $rname(&self, cx: &App) -> $rret {
                self.entity.read(cx).$rname(cx)
            } )*
        }
    };
}

screen_lifecycle! {
    update {
        /// Called once after the entity is created.
        init -> ();
        /// Called every time navigation arrives at this screen.
        set_active -> ();
        /// Called when navigation leaves this screen.
        set_inactive -> ();
        /// Re-fetches the screen's data.
        refresh -> ();
        /// Returns the screen's region overrides.
        ///
        /// Root calls this once when the screen is first created and caches
        /// the result.
        shell_regions -> RegionOverrides;
        /// Returns the screen's cached footing content.
        footing -> crate::bar::BarContent;
    }
    read {
        /// Whether a reload should be skipped.
        loading -> bool;
    }
}

/// A typed screen entity plus its renderable view.
///
/// `ScreenHandle` is what lets the root call [`Screen`] methods even though
/// the screen registry stores type-erased [`AnyView`]s.
pub struct ScreenHandle<S: Screen> {
    entity: Entity<S>,
    view: AnyView,
}

impl<S: Screen> ScreenHandle<S> {
    /// Wraps an entity created by a [`ScreenReg`] factory.
    pub fn new(entity: Entity<S>, view: AnyView) -> Self {
        Self { entity, view }
    }

    /// Returns the screen's entity.
    pub fn entity(&self) -> Entity<S> {
        self.entity.clone()
    }

    /// Returns the screen's type-erased view.
    pub fn view(&self) -> AnyView {
        self.view.clone()
    }
}
