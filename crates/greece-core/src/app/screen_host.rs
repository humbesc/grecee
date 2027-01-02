//! Screen storage and lifecycle: lazy creation, cached shell inputs, activation.

use crate::routing::RouteKey;
use crate::screen::ScreenLifecycle;
use crate::shell::RegionOverrides;
use gpui::{
    AnyElement, AnyView, App as GpuiApp, Bounds, Context, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Render, Window,
};
use greece_ui::ui_memory::UiScope;
use std::any::TypeId;
use std::collections::HashMap;
use std::rc::Rc;

use super::RegisteredScreen;

/// A screen's view drawn inside that screen's [`UiScope`].
///
/// A component reads the scope in its constructor, which runs while the screen
/// renders. GPUI renders a child view during the parent's layout, so the scope
/// is held across the child's whole layout, prepaint and paint. Each screen has
/// its own wrapper, so a transition cannot leak one name into the other (6.4).
pub(super) struct ScreenScope {
    name: Rc<str>,
    view: AnyView,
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

impl IntoElement for Scoped {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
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
        cx: &mut GpuiApp,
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
        cx: &mut GpuiApp,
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
        cx: &mut GpuiApp,
    ) {
        let _scope = UiScope::enter(&self.name);
        self.child.paint(window, cx);
    }
}

/// What a screen hands the shell when it becomes active.
pub(super) struct Arrival {
    pub view: Option<AnyView>,
    pub overrides: RegionOverrides,
    pub footing: crate::bar::BarContent,
}

/// Owns every registered screen, its lifecycle adapter and its cached shell inputs.
pub(super) struct ScreenHost {
    screens: HashMap<RouteKey, Option<AnyView>>,
    /// The view the shell shows: the screen inside its [`ScreenScope`].
    scoped: HashMap<RouteKey, AnyView>,
    lifecycle: HashMap<RouteKey, Box<dyn ScreenLifecycle>>,
    /// Region overrides cached when each screen is first created.
    region_overrides: HashMap<RouteKey, RegionOverrides>,
    /// Footing content cached when each screen is first created.
    footings: HashMap<RouteKey, crate::bar::BarContent>,
    pub(super) registrations: HashMap<RouteKey, RegisteredScreen>,
    screen_types: HashMap<TypeId, RouteKey>,
    pub(super) active: Option<RouteKey>,
}

impl ScreenHost {
    pub(super) fn new(
        registrations: HashMap<RouteKey, RegisteredScreen>,
        screen_types: HashMap<TypeId, RouteKey>,
    ) -> Self {
        Self {
            screens: registrations.keys().map(|key| (*key, None)).collect(),
            scoped: HashMap::new(),
            lifecycle: HashMap::new(),
            region_overrides: HashMap::new(),
            footings: HashMap::new(),
            registrations,
            screen_types,
            active: None,
        }
    }

    /// The shell a route asks for, or `None` for the default.
    pub(super) fn requested_shell(&self, key: RouteKey) -> Option<crate::shell::ShellId> {
        self.registrations
            .get(&key)
            .map(|registered| registered.reg.shell.clone())
    }

    pub(super) fn view(&self, key: RouteKey) -> Option<AnyView> {
        self.screens.get(&key).and_then(Clone::clone)
    }

    pub(super) fn key_for<S: 'static>(&self) -> Option<RouteKey> {
        self.screen_types.get(&TypeId::of::<S>()).copied()
    }

    pub(super) fn eager_keys(&self) -> Vec<RouteKey> {
        self.registrations
            .values()
            .filter(|registered| registered.reg.eager)
            .map(|registered| registered.reg.key)
            .collect()
    }

    /// Creates the screen for `key` once and caches what the shell needs from it.
    pub(super) fn ensure(&mut self, key: RouteKey, cx: &mut GpuiApp) {
        if self.view(key).is_some() {
            return;
        }
        let Some(registration) = self.registrations.get(&key) else {
            panic!("greece: no screen registered for route key {key:?}");
        };
        let view = (registration.reg.factory)(cx);
        let mut lifecycle = registration
            .lifecycle
            .as_ref()
            .map(|factory| factory(view.clone()));
        self.screen_types.entry(view.entity_type()).or_insert(key);
        if let Some(lifecycle) = lifecycle.as_mut() {
            lifecycle.init(cx);
        }
        let overrides = lifecycle
            .as_mut()
            .map(|lifecycle| lifecycle.shell_regions(cx))
            .unwrap_or_default();
        let footing = lifecycle
            .as_mut()
            .map(|lifecycle| lifecycle.footing(cx))
            .unwrap_or_default();

        if !registration.reg.name.is_empty() {
            let name: Rc<str> = Rc::from(registration.reg.name);
            let scope = ScreenScope {
                name,
                view: view.clone(),
            };
            let scoped: AnyView = cx.new(|_| scope).into();
            crate::screen::name_screen_view(&scoped, registration.reg.name);
            self.scoped.insert(key, scoped);
        }
        self.screens.insert(key, Some(view));
        if let Some(lifecycle) = lifecycle {
            self.lifecycle.insert(key, lifecycle);
        }
        self.region_overrides.insert(key, overrides);
        self.footings.insert(key, footing);
    }

    /// What the shell shows for `key`.
    pub(super) fn arrival(&self, key: RouteKey) -> Arrival {
        Arrival {
            view: self.scoped.get(&key).cloned().or_else(|| self.view(key)),
            overrides: self.region_overrides.get(&key).cloned().unwrap_or_default(),
            footing: self.footings.get(&key).cloned().unwrap_or_default(),
        }
    }

    pub(super) fn deactivate(&mut self, key: RouteKey, cx: &mut GpuiApp) {
        if let Some(lifecycle) = self.lifecycle.get_mut(&key) {
            lifecycle.set_inactive(cx);
        }
    }

    pub(super) fn activate(&mut self, key: RouteKey, cx: &mut GpuiApp) {
        if let Some(lifecycle) = self.lifecycle.get_mut(&key) {
            lifecycle.set_active(cx);
        }
        self.active = Some(key);
    }

    /// Re-runs the active screen's refresh hook unless it is loading.
    /// Returns true when a refresh ran.
    pub(super) fn reload_active(&mut self, cx: &mut GpuiApp) -> bool {
        let Some(lifecycle) = self.active.and_then(|key| self.lifecycle.get_mut(&key)) else {
            return false;
        };
        if lifecycle.loading(cx) {
            return false;
        }
        lifecycle.refresh(cx);
        true
    }

    /// Drops a screen. Returns true when it was the active one.
    pub(super) fn remove(&mut self, key: RouteKey) -> bool {
        let was_active = self.active == Some(key);
        self.screens.remove(&key);
        if let Some(scoped) = self.scoped.remove(&key) {
            crate::screen::forget_screen_view(&scoped);
        }
        self.lifecycle.remove(&key);
        self.region_overrides.remove(&key);
        self.footings.remove(&key);
        self.screen_types.retain(|_, registered| *registered != key);
        if was_active {
            self.active = None;
        }
        was_active
    }
}
