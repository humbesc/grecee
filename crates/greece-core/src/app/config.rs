//! Application configuration and Fluent resource loading.

use gpui::{Global, Pixels, Size, px, size};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

/// The default window minimum size in logical pixels.
pub const DEFAULT_MIN_SIZE: Size<Pixels> = size(px(480.0), px(400.0));
pub const DEFAULT_BOUNDS_SIZE: Size<Pixels> = size(px(960.0), px(640.0));
/// Application-level paths and settings exposed for later wiring.
#[derive(Clone, Debug, Default)]
pub struct AppConfig {
    /// Directory containing the application's Fluent resources.
    pub ftl_dir: Option<PathBuf>,
}

impl Global for AppConfig {}

/// Loads an application's Fluent resources into the process-wide resolver.
///
/// `greece-core` owns the [`App::ftl_dir`](crate::app::App::ftl_dir) builder value but
/// must not depend on
/// `greece-ui`. The facade registers a loader that forwards to
/// `greece_ui::i18n::register_ftl_dir`; embedders can register their own
/// callback instead. This keeps the dependency direction one-way while making
/// application and framework strings share one resolver.
pub type FtlDirLoader = dyn Fn(&Path) -> Result<(), String> + Send + Sync + 'static;

static FTL_DIR_LOADER: RwLock<Option<Arc<FtlDirLoader>>> = RwLock::new(None);

/// Installs the process-wide Fluent directory loader.
///
/// The loader is called by [`App::run_in`](crate::app::App::run_in) when
/// [`App::ftl_dir`](crate::app::App::ftl_dir) was set. Only
/// one loader is active at a time; installing a new one replaces the previous
/// value.
pub fn set_ftl_dir_loader(loader: impl Fn(&Path) -> Result<(), String> + Send + Sync + 'static) {
    let mut slot = FTL_DIR_LOADER
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *slot = Some(Arc::new(loader));
}

/// Removes the process-wide Fluent directory loader.
pub fn clear_ftl_dir_loader() {
    let mut slot = FTL_DIR_LOADER
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *slot = None;
}

/// Runs the registered Fluent directory loader for `path`.
///
/// Returns an error when no loader is installed or the loader rejects the
/// directory. The caller decides whether that is fatal.
pub fn load_ftl_dir(path: &Path) -> Result<(), String> {
    let loader = FTL_DIR_LOADER
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    match loader {
        Some(loader) => loader(path),
        None => Err(format!(
            "greece: no Fluent loader registered for {}; use greece::App or call \
             greece::install() before running",
            path.display()
        )),
    }
}
