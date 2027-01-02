use greece_core::gpui::{App, Bounds, TestAppContext, WindowBounds, point, px, size};
use greece_core::persistence::window_sync::{SavedBounds, WindowMode, resolve};
use greece_core::persistence::{self, FileStorage, Storage, ui_state};
use greece_core::{Io, init_stores};
use greece_ui::ui_memory::{UiKey, recall, remember};
use std::collections::HashMap;
use std::sync::Arc;

fn init_ui_state(cx: &mut App, dir: &std::path::Path) {
    let mut backends: HashMap<String, Arc<dyn Storage>> = HashMap::new();
    backends.insert("default".into(), Arc::new(FileStorage::at(dir)));
    let stores = vec![ui_state::store_def()];
    persistence::init(cx, "test.bundle", backends, None, &stores);
    cx.set_global(Io::new());
    init_stores(cx, stores);
    ui_state::install(cx);
}

#[gpui::test]
fn ui_json_round_trips(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let key = UiKey::new(["shell", "Workspace", "left", "size"]);
    cx.update(|cx| {
        init_ui_state(cx, dir.path());
        remember(&key, &312.0_f32, cx);
        persistence::save::<ui_state::UiState>(cx).unwrap();
    });
    assert!(dir.path().join("ui.json").exists());

    let other = tempfile::tempdir().unwrap();
    std::fs::copy(dir.path().join("ui.json"), other.path().join("ui.json")).unwrap();
    cx.update(|cx| {
        init_ui_state(cx, other.path());
        assert_eq!(recall::<f32>(&key, cx), Some(312.0));
    });
}

#[gpui::test]
fn damaged_ui_json_is_kept_as_bad(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("ui.json"), b"{").unwrap();
    cx.update(|cx| {
        init_ui_state(cx, dir.path());
        assert_eq!(recall::<f32>(&UiKey::new(["a"]), cx), None);
    });
    assert_eq!(std::fs::read(dir.path().join("ui.json.bad")).unwrap(), b"{");
}

fn display() -> Bounds<gpui::Pixels> {
    Bounds::new(point(px(0.0), px(0.0)), size(px(1920.0), px(1080.0)))
}

fn saved(x: f32, y: f32) -> SavedBounds {
    SavedBounds {
        x,
        y,
        w: 800.0,
        h: 600.0,
        mode: WindowMode::Windowed,
    }
}

#[test]
fn visible_bounds_are_restored() {
    let min = size(px(480.0), px(400.0));
    let got = resolve(Some(saved(100.0, 80.0)), &[display()], min);
    assert!(matches!(got, Some(WindowBounds::Windowed(b)) if b.origin.x == px(100.0)));
}

#[test]
fn off_screen_bounds_fall_back_to_centered() {
    let min = size(px(480.0), px(400.0));
    assert!(resolve(Some(saved(5000.0, 80.0)), &[display()], min).is_none());
    assert!(resolve(Some(saved(1850.0, 80.0)), &[display()], min).is_none());
    assert!(resolve(None, &[display()], min).is_none());
}

#[test]
fn maximized_keeps_restore_rect_and_size_is_clamped() {
    let min = size(px(480.0), px(400.0));
    let mut s = saved(10.0, 10.0);
    s.mode = WindowMode::Maximized;
    s.w = 100.0;
    let got = resolve(Some(s), &[display()], min);
    assert!(matches!(got, Some(WindowBounds::Maximized(b)) if b.size.width == px(480.0)));
}

mod theme {
    use super::*;
    use greece_core::persistence::theme_sync;
    use greece_ui::theme::{Theme, set_theme};
    use greece_ui::{AppearanceSettings, ThemeChoice};

    fn saved_fact(cx: &App) -> Option<AppearanceSettings> {
        recall(&theme_sync::key(), cx)
    }

    #[gpui::test]
    fn saved_theme_beats_app_theme(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        cx.update(|cx| {
            init_ui_state(cx, dir.path());
            let dark = AppearanceSettings {
                theme: ThemeChoice::Dark,
                ..Default::default()
            };
            remember(&theme_sync::key(), &dark, cx);
            Theme::light().register(cx); // the App::theme initializer
            theme_sync::init(cx);
            assert!(greece_ui::theme::ThemeContextExt::theme(&*cx).is_dark);
        });
    }

    #[gpui::test]
    fn nothing_saved_keeps_app_theme(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        cx.update(|cx| {
            init_ui_state(cx, dir.path());
            Theme::light().register(cx);
            theme_sync::init(cx);
            assert!(!greece_ui::theme::ThemeContextExt::theme(&*cx).is_dark);
        });
    }

    #[gpui::test]
    fn direct_set_theme_is_saved(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        cx.update(|cx| {
            init_ui_state(cx, dir.path());
            Theme::light().register(cx);
            theme_sync::init(cx);
        });
        cx.update(|cx| {
            assert!(saved_fact(cx).is_none());
            set_theme(Theme::dark(), cx);
        });
        cx.update(|cx| {
            let saved = saved_fact(cx).expect("theme saved");
            assert_eq!(saved.theme, ThemeChoice::Dark);
        });
    }

    #[gpui::test]
    fn restore_is_not_written_back(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        cx.update(|cx| {
            init_ui_state(cx, dir.path());
            // Opacity 0.1 is clamped to 0.2 by `apply`; a write-back would show it.
            let odd = AppearanceSettings {
                theme: ThemeChoice::Dark,
                opacity: 0.1,
                ..Default::default()
            };
            remember(&theme_sync::key(), &odd, cx);
            Theme::light().register(cx);
            theme_sync::init(cx);
        });
        cx.update(|cx| {
            assert_eq!(saved_fact(cx).unwrap().opacity, 0.1);
        });
    }
}
