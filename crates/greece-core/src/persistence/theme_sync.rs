//! Theme persistence (D13, D17): the appearance is saved however it is set,
//! and the saved value beats `App::theme` at startup.
//!
//! Order at startup: app theme, stores loaded, [`init`] (restore, then
//! observers). The observers are installed after the restore, so a restore is
//! not written back.

use gpui::App;
use greece_ui::AppearanceSettings;
use greece_ui::motion::MotionSettings;
use greece_ui::theme::ThemeState;
use greece_ui::ui_memory::{UiKey, forget, recall, remember};

pub fn key() -> UiKey {
    UiKey::new(["theme", "appearance"])
}

/// Forget the saved theme, so `App::theme` wins again at the next start.
pub fn forget_saved(cx: &mut App) {
    forget(&key(), cx);
}

/// Applies the saved appearance, if any. Returns whether one was applied.
pub fn restore(cx: &mut App) -> bool {
    match recall::<AppearanceSettings>(&key(), cx) {
        Some(saved) => {
            saved.apply(cx);
            true
        }
        None => false,
    }
}

fn save_current(cx: &mut App) {
    if let Some(current) = AppearanceSettings::from_globals(cx) {
        remember(&key(), &current, cx);
    }
}

/// Saves on every change of the theme or motion globals.
fn observe(cx: &mut App) {
    cx.observe_global::<ThemeState>(save_current).detach();
    cx.observe_global::<MotionSettings>(save_current).detach();
}

/// Restores the saved appearance, then starts saving changes.
///
/// Observers start after the pending change notices of the restore have run
/// (`defer`), so the restore itself is not saved again.
pub fn init(cx: &mut App) {
    restore(cx);
    cx.defer(observe);
}
