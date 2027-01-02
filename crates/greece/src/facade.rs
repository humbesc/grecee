//! Facade-only integration between `greece-core` and `greece-ui`.
//!
//! The core crate owns application orchestration but must not depend on the
//! UI crate. The facade installs the small callbacks that connect core
//! extension points (Fluent directory loading and the nav bar renderer) to their
//! `greece-ui` implementations. `greece::App` wraps `greece_core::App` so the
//! callbacks are installed automatically for application code.

use greece_core::gpui::{App as GpuiApp, IntoElement, Pixels, Size};
use greece_core::{AnyRoute, IntoDialog, Route, RouteRegistration, Screen, Shell, Store};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Once;

/// Installs the facade's process-wide integrations.
///
/// This is idempotent and is called automatically by [`App::new`],
/// [`App::run`], [`App::run_with`], and [`App::run_in`]. Call it directly when
/// using `greece_core::App` and you still want `ftl_dir` and the nav bar
/// to use `greece-ui`.
pub fn install() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        greece_core::app::set_ftl_dir_loader(|path| {
            greece_ui::i18n::register_ftl_dir(path)
                .map(|_| ())
                .map_err(|error| error.to_string())
        });

        greece_core::set_nav_bar_renderer_factory(|| {
            greece_core::NavBarRenderer::new(|model, _window, _cx| {
                let greece_core::NavBarModel {
                    groups,
                    active,
                    collapsed,
                    on_navigate,
                } = model;
                let mut keys = Vec::new();
                let mut ui_groups = Vec::new();
                for group in groups {
                    let mut items = Vec::new();
                    for entry in group.entries {
                        let id = keys.len();
                        keys.push(entry.key);
                        let icon = greece_ui::IconSource::SvgPath(entry.icon.path().clone());
                        items.push(greece_ui::NavBarItem::new(id, entry.label, icon));
                    }
                    ui_groups.push(greece_ui::NavBarGroup::new(group.label, items));
                }
                let active_id =
                    active.and_then(|key| keys.iter().position(|candidate| *candidate == key));
                let keys = Rc::new(keys);
                let on_activate = {
                    let keys = keys.clone();
                    move |id, window: &mut greece_core::gpui::Window, cx: &mut GpuiApp| {
                        if let Some(key) = keys.get(id).copied() {
                            on_navigate(key, window, cx);
                        }
                    }
                };
                greece_ui::NavBar::from_groups(ui_groups)
                    .active(active_id)
                    .collapsed(collapsed)
                    .on_activate(on_activate)
                    .into_any_element()
            })
        });
    });
}

/// Application builder used by the `greece` facade.
///
/// Every method delegates to [`greece_core::App`]. The wrapper exists so
/// constructing an application through `greece` installs the Fluent loader
/// and nav bar renderer without requiring the caller to know
/// about the bridge.
pub struct App {
    inner: greece_core::App,
}

impl App {
    /// Creates an application builder for `bundle_id`.
    pub fn new(bundle_id: impl Into<String>) -> Self {
        install();
        Self {
            inner: greece_core::App::new(bundle_id),
        }
    }

    /// Sets the window title.
    pub fn title(mut self, title: impl Into<greece_core::gpui::SharedString>) -> Self {
        self.inner = self.inner.title(title);
        self
    }

    /// Sets the window minimum size in logical pixels.
    pub fn min_size(mut self, min_size: Size<Pixels>) -> Self {
        self.inner = self.inner.min_size(min_size);
        self
    }

    /// Sets the route the application boots at.
    pub fn initial<R>(mut self, route: R) -> Self
    where
        R: Route + AnyRoute + RouteRegistration,
    {
        self.inner = self.inner.initial(route);
        self
    }

    /// Registers a shell.
    pub fn shell<S: Shell>(mut self, shell: S) -> Self {
        self.inner = self.inner.shell(shell);
        self
    }

    /// Alias for [`App::shell`].
    #[deprecated(note = "use `shell`")]
    pub fn register_shell<S: Shell>(mut self, shell: S) -> Self {
        self.inner = self.inner.shell(shell);
        self
    }

    /// Registers a shell created by a factory during startup.
    ///
    /// The factory runs after router and store globals exist, before the window
    /// opens, so it can create panel entities and subscribe them without
    /// requiring `gpui_platform` or a custom bootstrap.
    pub fn shell_with<S, F>(mut self, factory: F) -> Self
    where
        S: Shell,
        F: FnOnce(&mut GpuiApp) -> S + 'static,
    {
        self.inner = self.inner.shell_with(factory);
        self
    }

    /// Alias for [`App::shell_with`].
    #[deprecated(note = "use `shell_with`")]
    pub fn register_shell_with<S, F>(mut self, factory: F) -> Self
    where
        S: Shell,
        F: FnOnce(&mut GpuiApp) -> S + 'static,
    {
        self.inner = self.inner.shell_with(factory);
        self
    }

    /// Registers a shell under an explicit id.
    pub fn shell_named<S: Shell>(mut self, id: impl Into<greece_core::ShellId>, shell: S) -> Self {
        self.inner = self.inner.shell_named(id, shell);
        self
    }

    /// Alias for [`App::shell_named`].
    #[deprecated(note = "use `shell_named`")]
    pub fn register_shell_named<S: Shell>(
        mut self,
        id: impl Into<greece_core::ShellId>,
        shell: S,
    ) -> Self {
        self.inner = self.inner.shell_named(id, shell);
        self
    }

    /// Registers a factory-created shell under an explicit id.
    pub fn shell_named_with<S, F>(mut self, id: impl Into<greece_core::ShellId>, factory: F) -> Self
    where
        S: Shell,
        F: FnOnce(&mut GpuiApp) -> S + 'static,
    {
        self.inner = self.inner.shell_named_with(id, factory);
        self
    }

    /// Alias for [`App::shell_named_with`].
    #[deprecated(note = "use `shell_named_with`")]
    pub fn register_shell_named_with<S, F>(
        mut self,
        id: impl Into<greece_core::ShellId>,
        factory: F,
    ) -> Self
    where
        S: Shell,
        F: FnOnce(&mut GpuiApp) -> S + 'static,
    {
        self.inner = self.inner.shell_named_with(id, factory);
        self
    }

    /// Registers a screen from `#[derive(Screen)]`.
    pub fn route(mut self, reg: greece_core::ScreenReg) -> Self {
        self.inner = self.inner.route(reg);
        self
    }

    /// Registers a screen together with its typed lifecycle implementation.
    pub fn route_with<S>(mut self, reg: greece_core::ScreenReg) -> Self
    where
        S: Screen,
        S::Route: RouteRegistration,
    {
        self.inner = self.inner.route_with::<S>(reg);
        self
    }

    /// Registers a route enum for the startup registration assertion.
    pub fn route_type<R>(mut self) -> Self
    where
        R: Route + RouteRegistration,
    {
        self.inner = self.inner.route_type::<R>();
        self
    }

    /// Registers a dialog factory.
    pub fn dialog<D>(mut self, factory: impl Fn(&mut GpuiApp) -> D + 'static) -> Self
    where
        D: IntoDialog + 'static,
    {
        self.inner = self.inner.dialog(factory);
        self
    }

    /// Registers a store.
    pub fn store<S: Store>(mut self) -> Self {
        self.inner = self.inner.store::<S>();
        self
    }

    /// Registers a store that is loaded and automatically autosaved.
    pub fn persisted<S>(mut self) -> Self
    where
        S: Store + greece_core::persistence::Persist,
    {
        self.inner = self.inner.persisted::<S>();
        self
    }

    /// Registers a named persistence storage backend.
    pub fn storage(
        mut self,
        name: impl Into<String>,
        storage: impl greece_core::persistence::Storage,
    ) -> Self {
        self.inner = self.inner.storage(name, storage);
        self
    }

    /// Replaces the secret store (default: the OS keyring).
    pub fn secrets(mut self, store: impl greece_core::persistence::SecretStore) -> Self {
        self.inner = self.inner.secrets(store);
        self
    }

    /// Overrides the default persistence state directory.
    pub fn state_dir(mut self, dir: impl Into<std::path::PathBuf>) -> Self {
        self.inner = self.inner.state_dir(dir);
        self
    }

    /// Sets the responsive breakpoints used by shells.
    pub fn breakpoints(mut self, breakpoints: greece_core::Breakpoints) -> Self {
        self.inner = self.inner.breakpoints(breakpoints);
        self
    }

    /// Enables or disables the default Workspace nav bar.
    pub fn nav_bar(mut self, nav_bar: bool) -> Self {
        self.inner = self.inner.nav_bar(nav_bar);
        self
    }

    /// Registers a theme initializer.
    pub fn theme(mut self, theme: impl FnOnce(&mut GpuiApp) + 'static) -> Self {
        self.inner = self.inner.theme(theme);
        self
    }

    /// Sets the directory containing the application's Fluent resources.
    ///
    /// The directory is loaded through the `greece-ui` resolver during
    /// startup, so `t!` resolves application and framework strings through the
    /// same locale chain.
    pub fn ftl_dir(mut self, path: impl Into<PathBuf>) -> Self {
        self.inner = self.inner.ftl_dir(path);
        self
    }

    /// Builds the GPUI application, opens one window, and runs the event loop.
    pub fn run(self) {
        install();
        self.inner.run();
    }

    /// Runs the application on a caller-provided GPUI application.
    pub fn run_with(self, application: greece_core::gpui::Application) {
        install();
        self.inner.run_with(application);
    }

    /// Bootstraps the application into an existing GPUI context.
    pub fn run_in(self, cx: &mut GpuiApp) {
        install();
        self.inner.run_in(cx);
    }

    /// Returns the underlying core builder.
    pub fn into_core(self) -> greece_core::App {
        self.inner
    }
}

impl From<App> for greece_core::App {
    fn from(app: App) -> Self {
        app.inner
    }
}

impl From<greece_core::App> for App {
    fn from(inner: greece_core::App) -> Self {
        install();
        Self { inner }
    }
}
