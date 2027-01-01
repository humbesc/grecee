//! Shell storage: the registered shells, their order and the active one.

use crate::shell::{RegionOverrides, Shell, ShellId, TitleBarOptions};
use gpui::{
    App as GpuiApp, AppContext, InteractiveElement, IntoElement, ParentElement, Pixels, Styled, div,
};
use std::collections::HashMap;

use super::AnyShell;
use super::screen_host::Arrival;
use super::shell::ShellHandle;

/// Owns the shell map and which shell is showing.
pub(super) struct ShellHost {
    map: HashMap<ShellId, Box<dyn AnyShell>>,
    pub(super) order: Vec<ShellId>,
    pub(super) active: ShellId,
}

impl ShellHost {
    pub(super) fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: Vec::new(),
            active: ShellId::DEFAULT,
        }
    }

    /// Adds a shell; a later registration with the same id replaces the earlier one.
    pub(super) fn register(&mut self, id: ShellId, shell: Box<dyn AnyShell>) {
        if !self.map.contains_key(&id) {
            self.order.push(id.clone());
        }
        self.map.insert(id, shell);
    }

    /// Adds entity `S` under `id` unless a registration already owns the id.
    pub(super) fn ensure_builtin<S>(
        &mut self,
        id: ShellId,
        make: impl FnOnce() -> S,
        cx: &mut GpuiApp,
    ) where
        S: Shell + 'static,
    {
        if self.map.contains_key(&id) {
            return;
        }
        let entity = cx.new(move |_| make());
        self.order.push(id.clone());
        self.map
            .insert(id.clone(), Box::new(ShellHandle::new(id, entity)));
    }

    pub(super) fn get(&self, id: &ShellId) -> Option<&dyn AnyShell> {
        self.map.get(id).map(|shell| shell.as_ref())
    }

    pub(super) fn has(&self, id: &ShellId) -> bool {
        self.map.contains_key(id)
    }

    pub(super) fn set_breakpoints(
        &mut self,
        breakpoints: crate::room::Breakpoints,
        cx: &mut GpuiApp,
    ) {
        for shell in self.map.values_mut() {
            shell.set_breakpoints(breakpoints, cx);
        }
    }

    pub(super) fn active_shell(&self) -> Option<&dyn AnyShell> {
        self.get(&self.active)
    }

    pub(super) fn title_bar_options(&self, cx: &GpuiApp) -> TitleBarOptions {
        self.active_shell()
            .map(|shell| shell.title_bar_options(cx))
            .unwrap_or_default()
    }

    /// The shell a screen should appear in: its request, else the default, else the first.
    pub(super) fn target_for(&self, requested: Option<ShellId>) -> ShellId {
        let requested = requested.unwrap_or_default();
        if self.map.contains_key(&requested) {
            return requested;
        }
        if self.map.contains_key(&ShellId::DEFAULT) {
            return ShellId::DEFAULT;
        }
        self.order.first().cloned().unwrap_or_default()
    }

    /// Makes `target` active and shows `arrival` in it.
    ///
    /// Empty overrides restore the shell defaults, so stale regions never
    /// survive a transition between screens.
    pub(super) fn show(&mut self, target: ShellId, arrival: Arrival, cx: &mut GpuiApp) {
        self.active = target.clone();
        if let Some(shell) = self.map.get_mut(&target) {
            if let Some(view) = arrival.view {
                shell.set_content(view, cx);
            }
            shell.set_region_overrides(arrival.overrides, cx);
            shell.set_footing_content(arrival.footing, cx);
        }
    }

    /// Empties the active shell after its screen was destroyed.
    pub(super) fn clear_active(&mut self, cx: &mut GpuiApp) {
        if let Some(shell) = self.map.get_mut(&self.active) {
            shell.clear_content(cx);
            shell.set_region_overrides(RegionOverrides::new(), cx);
        }
    }

    /// The element that holds the active shell below the title bar.
    pub(super) fn host_element(&self, top: Pixels) -> impl IntoElement {
        let mut host = div()
            .debug_selector(|| "greece-shell-host".to_string())
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .top(top);
        if let Some(shell) = self.active_shell() {
            host = host.child(shell.view());
        }
        host
    }
}
