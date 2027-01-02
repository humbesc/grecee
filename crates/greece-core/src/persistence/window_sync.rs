//! Window bounds persistence (D18): save on move/resize, restore at startup.
//!
//! The fact `window/bounds` lives in `UiState`, so the normal debounce makes a
//! drag one write.

use gpui::{App, Bounds, Context, Pixels, Size, Window, WindowBounds, point, px, size};
use greece_ui::ui_memory::{UiKey, recall, remember};
use serde::{Deserialize, Serialize};

/// Smallest part of the saved rectangle that must show on a display.
const MIN_VISIBLE: Size<Pixels> = size(px(120.0), px(60.0));

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowMode {
    Windowed,
    Maximized,
    Fullscreen,
}

/// The stored shape of `window/bounds`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedBounds {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub mode: WindowMode,
}

impl SavedBounds {
    pub fn from_window(bounds: WindowBounds) -> Self {
        let (rect, mode) = match bounds {
            WindowBounds::Windowed(rect) => (rect, WindowMode::Windowed),
            WindowBounds::Maximized(rect) => (rect, WindowMode::Maximized),
            WindowBounds::Fullscreen(rect) => (rect, WindowMode::Fullscreen),
        };
        Self {
            x: rect.origin.x.into(),
            y: rect.origin.y.into(),
            w: rect.size.width.into(),
            h: rect.size.height.into(),
            mode,
        }
    }

    fn rect(&self) -> Bounds<Pixels> {
        Bounds::new(point(px(self.x), px(self.y)), size(px(self.w), px(self.h)))
    }
}

pub fn key() -> UiKey {
    UiKey::new(["window", "bounds"])
}

/// Picks the bounds to open with. `None` means: center the default size.
///
/// The saved rectangle is used only when at least 120 x 60 of it shows on one
/// of `displays`. Its size is raised to `min_size`.
pub fn resolve(
    saved: Option<SavedBounds>,
    displays: &[Bounds<Pixels>],
    min_size: Size<Pixels>,
) -> Option<WindowBounds> {
    let saved = saved?;
    let mut rect = saved.rect();
    if !(saved.x.is_finite() && saved.y.is_finite() && saved.w.is_finite() && saved.h.is_finite()) {
        return None;
    }
    rect.size.width = rect.size.width.max(min_size.width);
    rect.size.height = rect.size.height.max(min_size.height);
    let shows = displays.iter().any(|display| {
        let seen = display.intersect(&rect);
        seen.size.width >= MIN_VISIBLE.width && seen.size.height >= MIN_VISIBLE.height
    });
    if !shows {
        return None;
    }
    Some(match saved.mode {
        WindowMode::Windowed => WindowBounds::Windowed(rect),
        WindowMode::Maximized => WindowBounds::Maximized(rect),
        WindowMode::Fullscreen => WindowBounds::Fullscreen(rect),
    })
}

/// Bounds for the main window: the saved ones, else centered at `default_size`.
pub fn initial_bounds(
    cx: &App,
    min_size: Size<Pixels>,
    default_size: Size<Pixels>,
) -> WindowBounds {
    let displays: Vec<_> = cx.displays().iter().map(|d| d.bounds()).collect();
    let saved: Option<SavedBounds> = recall(&key(), cx);
    resolve(saved, &displays, min_size)
        .unwrap_or_else(|| WindowBounds::Windowed(Bounds::centered(None, default_size, cx)))
}

/// Saves the window bounds of `window` whenever they change.
pub fn watch<T: 'static>(window: &mut Window, cx: &mut Context<T>) {
    cx.observe_window_bounds(window, |_, window, cx| {
        remember(
            &key(),
            &SavedBounds::from_window(window.window_bounds()),
            cx,
        );
    })
    .detach();
}
