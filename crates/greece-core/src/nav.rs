//! Navigation metadata and the shell/UI bridge for the default nav bar.
//!
//! Screens attach optional [`NavMetadata`] to their [`ScreenReg`]. When the
//! application starts, the registrations are collected in route-registration
//! order into a [`NavRegistry`] global. `greece-core` owns that model and can
//! render a minimal fallback, while `greece::install()` registers a renderer
//! backed by the richer `greece-ui` primitives.

use crate::routing::{AnyRoute, RouteKey};
use crate::screen::ScreenReg;
use gpui::{AnyElement, App, Global, SharedString, Window};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, RwLock};

/// Icon source attached to a navigation entry.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum NavIcon {
    /// An SVG or image path resolved by the application's asset source.
    Path(SharedString),
}

impl NavIcon {
    /// Returns the icon path.
    pub fn path(&self) -> &SharedString {
        match self {
            Self::Path(path) => path,
        }
    }
}

impl From<&'static str> for NavIcon {
    fn from(path: &'static str) -> Self {
        Self::Path(path.into())
    }
}

impl From<String> for NavIcon {
    fn from(path: String) -> Self {
        Self::Path(path.into())
    }
}

impl From<SharedString> for NavIcon {
    fn from(path: SharedString) -> Self {
        Self::Path(path)
    }
}

impl From<&Path> for NavIcon {
    fn from(path: &Path) -> Self {
        Self::Path(path.to_string_lossy().into_owned().into())
    }
}

impl From<PathBuf> for NavIcon {
    fn from(path: PathBuf) -> Self {
        Self::Path(path.to_string_lossy().into_owned().into())
    }
}

/// Optional navigation metadata attached to a [`ScreenReg`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavMetadata {
    /// Visible navigation label and accessible name.
    pub label: SharedString,
    /// Icon shown beside the label and in the collapsed rail.
    pub icon: NavIcon,
    /// Optional group heading.
    pub group: Option<SharedString>,
}

impl NavMetadata {
    /// Creates navigation metadata from a label and icon.
    pub fn new(label: impl Into<SharedString>, icon: impl Into<NavIcon>) -> Self {
        Self {
            label: label.into(),
            icon: icon.into(),
            group: None,
        }
    }

    /// Assigns the entry to a group.
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }
}

/// Creates a fresh route value for a registered screen.
pub type RouteFactory = Arc<dyn Fn() -> Box<dyn AnyRoute> + 'static>;

/// One navigation entry in route-registration order.
#[derive(Clone)]
pub struct NavEntry {
    /// Stable key of the registered route.
    pub key: RouteKey,
    /// Visible label.
    pub label: SharedString,
    /// Icon shown in expanded and collapsed modes.
    pub icon: NavIcon,
    /// Optional group heading.
    pub group: Option<SharedString>,
    route_factory: Option<RouteFactory>,
}

impl std::fmt::Debug for NavEntry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NavEntry")
            .field("key", &self.key)
            .field("label", &self.label)
            .field("icon", &self.icon)
            .field("group", &self.group)
            .finish_non_exhaustive()
    }
}

impl NavEntry {
    /// Returns a fresh route value when the registration carried a route
    /// factory.
    pub fn route(&self) -> Option<Box<dyn AnyRoute>> {
        self.route_factory.as_ref().map(|factory| factory())
    }
}

/// Navigation entries grouped by first-registration order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NavGroup {
    /// Group heading, or `None` for ungrouped entries.
    pub label: Option<SharedString>,
    /// Entries in route-registration order.
    pub entries: Vec<NavEntry>,
}

impl PartialEq for NavEntry {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.label == other.label
            && self.icon == other.icon
            && self.group == other.group
    }
}

impl Eq for NavEntry {}

/// The application's navigation metadata in registration order.
#[derive(Clone, Debug, Default)]
pub struct NavRegistry {
    entries: Vec<NavEntry>,
    groups: Vec<NavGroup>,
}

impl Global for NavRegistry {}

impl NavRegistry {
    /// Builds the registry from screen registrations.
    ///
    /// Groups are ordered by first appearance. Entries within each group keep
    /// their route-registration order.
    pub fn from_screen_regs<'a>(registrations: impl IntoIterator<Item = &'a ScreenReg>) -> Self {
        let mut registry = Self::default();
        for registration in registrations {
            let Some(metadata) = registration.nav.as_ref() else {
                continue;
            };
            if metadata.label.is_empty() {
                continue;
            }
            let entry = NavEntry {
                key: registration.key,
                label: metadata.label.clone(),
                icon: metadata.icon.clone(),
                group: metadata.group.clone(),
                route_factory: registration.route_factory.clone(),
            };
            if !registry
                .groups
                .iter()
                .any(|group| group.label == entry.group)
            {
                registry.groups.push(NavGroup {
                    label: entry.group.clone(),
                    entries: Vec::new(),
                });
            }
            registry
                .groups
                .iter_mut()
                .find(|group| group.label == entry.group)
                .expect("group was just inserted")
                .entries
                .push(entry.clone());
            registry.entries.push(entry);
        }
        registry
    }

    /// Every entry in route-registration order.
    pub fn entries(&self) -> &[NavEntry] {
        &self.entries
    }

    /// Entries grouped by first group appearance.
    pub fn groups(&self) -> &[NavGroup] {
        &self.groups
    }

    /// True when there is nothing to render.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Finds an entry by route key.
    pub fn entry(&self, key: RouteKey) -> Option<&NavEntry> {
        self.entries.iter().find(|entry| entry.key == key)
    }
}

/// Render-time data passed from `greece-core` to a registered nav renderer.
#[derive(Clone)]
pub struct NavBarModel {
    /// Grouped entries in display order.
    pub groups: Vec<NavGroup>,
    /// The active route, if any.
    pub active: Option<RouteKey>,
    /// True when only the 64px icon rail should be rendered.
    pub collapsed: bool,
    /// Navigate to a route key.
    pub on_navigate: Rc<dyn Fn(RouteKey, &mut Window, &mut App) + 'static>,
}

/// A type-erased nav bar renderer installed by the facade.
#[derive(Clone)]
pub struct NavBarRenderer {
    render: Rc<dyn Fn(NavBarModel, &mut Window, &mut App) -> AnyElement + 'static>,
}

impl NavBarRenderer {
    /// Wraps a render callback.
    pub fn new(
        render: impl Fn(NavBarModel, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            render: Rc::new(render),
        }
    }

    /// Renders the nav bar into a dynamic element.
    pub fn render(&self, model: NavBarModel, window: &mut Window, cx: &mut App) -> AnyElement {
        (self.render)(model, window, cx)
    }
}

impl Global for NavBarRenderer {}

type NavBarRendererFactory = dyn Fn() -> NavBarRenderer + Send + Sync + 'static;

static NAV_BAR_RENDERER_FACTORY: RwLock<Option<Arc<NavBarRendererFactory>>> = RwLock::new(None);

/// Installs the facade's nav bar renderer factory.
///
/// The factory runs during [`App::run_in`](crate::app::App::run_in) and the
/// resulting renderer is stored as a GPUI global for shells to use.
pub fn set_nav_bar_renderer_factory(factory: impl Fn() -> NavBarRenderer + Send + Sync + 'static) {
    let mut slot = NAV_BAR_RENDERER_FACTORY
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *slot = Some(Arc::new(factory));
}

/// Removes the nav bar renderer factory.
pub fn clear_nav_bar_renderer_factory() {
    let mut slot = NAV_BAR_RENDERER_FACTORY
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *slot = None;
}

pub(crate) fn create_nav_bar_renderer() -> Option<NavBarRenderer> {
    let factory = NAV_BAR_RENDERER_FACTORY
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    factory.map(|factory| factory())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routing::{AnyRoute, Route};
    use gpui::{AnyView, AppContext, TestAppContext};
    use std::any::Any;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum TestRoute {
        Home,
        Counter,
        Focus,
    }

    impl Route for TestRoute {
        fn route_key(&self) -> RouteKey {
            let index = match self {
                Self::Home => 0,
                Self::Counter => 1,
                Self::Focus => 2,
            };
            RouteKey::of::<Self>(index)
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

    fn registration(
        route: TestRoute,
        label: &'static str,
        group: Option<&'static str>,
        _cx: &mut gpui::App,
    ) -> ScreenReg {
        let mut reg = ScreenReg {
            name: "",
            key: Route::route_key(&route),
            shell: Default::default(),
            factory: Box::new(|cx: &mut gpui::App| AnyView::from(cx.new(|_| gpui::Empty))),
            eager: false,
            nav: Some(NavMetadata {
                label: label.into(),
                icon: NavIcon::from("icons/home.svg"),
                group: group.map(Into::into),
            }),
            route_factory: Some(Arc::new(move || Box::new(route.clone()))),
        };
        reg.nav = Some(NavMetadata::new(label, "icons/home.svg").group(group.unwrap_or("")));
        if group.is_none() {
            reg.nav.as_mut().unwrap().group = None;
        }
        reg
    }

    #[gpui::test]
    fn nav_registry_groups_by_first_registration_and_keeps_route_order(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let registrations = vec![
                registration(TestRoute::Home, "Home", Some("Main"), cx),
                registration(TestRoute::Counter, "Counter", Some("Tools"), cx),
                registration(TestRoute::Focus, "Focus", Some("Main"), cx),
            ];
            let registry = NavRegistry::from_screen_regs(&registrations);

            assert_eq!(registry.entries().len(), 3);
            assert_eq!(registry.groups().len(), 2);
            assert_eq!(registry.groups()[0].label.as_deref(), Some("Main"));
            assert_eq!(registry.groups()[0].entries.len(), 2);
            assert_eq!(registry.groups()[0].entries[0].label.as_ref(), "Home");
            assert_eq!(registry.groups()[0].entries[1].label.as_ref(), "Focus");
            assert_eq!(registry.groups()[1].label.as_deref(), Some("Tools"));
            assert_eq!(registry.groups()[1].entries[0].label.as_ref(), "Counter");
        });
    }
}
