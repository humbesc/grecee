//! Compile-time checks that the derive macros target the public greece-core API.

use greece_core::gpui::{AnyView, AppContext, Context, IntoElement, Render, Window, div};
use greece_core::{RouteKey, Screen, ScreenReg, ShellId};

#[derive(Clone, Debug, PartialEq, Eq, greece_macros::Route)]
enum AppRoute {
    Home,
    #[route(shell = "Fullscreen")]
    NowPlaying,
}

#[derive(Default, greece_macros::Screen)]
#[screen(route = AppRoute::Home)]
struct HomeScreen;

impl Screen for HomeScreen {
    type Route = AppRoute;
}

impl Render for HomeScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[derive(Default, greece_macros::Screen)]
#[screen(route = AppRoute::NowPlaying, eager)]
struct NowPlayingScreen;

impl Screen for NowPlayingScreen {
    type Route = AppRoute;
}

impl Render for NowPlayingScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[test]
fn screen_reg_matches_the_macro_contract() {
    let home: ScreenReg = HomeScreen::screen_reg();
    assert_eq!(home.key, AppRoute::Home.key());
    assert_eq!(home.shell, ShellId::default());
    assert!(!home.eager);

    let now_playing = NowPlayingScreen::screen_reg();
    assert_eq!(now_playing.key, AppRoute::NowPlaying.key());
    assert_eq!(now_playing.shell, ShellId::from_static("Fullscreen"));
    assert!(now_playing.eager);
}

#[test]
fn screen_factory_produces_the_screen_entity() {
    let cx = greece_core::gpui::TestAppContext::single();
    cx.update(|cx| {
        let view: AnyView = (HomeScreen::screen_reg().factory)(cx);
        assert!(view.downcast::<HomeScreen>().is_ok());
    });
}

#[test]
fn route_registration_covers_every_variant() {
    let entries = AppRoute::route_entries();
    let names: Vec<_> = entries.iter().map(|(_, name)| *name).collect();
    assert_eq!(names, vec!["AppRoute::Home", "AppRoute::NowPlaying"]);
    assert_eq!(entries[0].0, RouteKey::of::<AppRoute>(0));
    AppRoute::assert_registered(|_| true);
}
