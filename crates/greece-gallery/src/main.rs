//! The Greece gallery: the manual test bench and status board of the UI design system.
//!
//! It depends on the `greece` facade only, exactly as an application would.

// The derive macros expand to `::greece_core::...`. The gallery depends on the
// facade only, and the facade re-exports everything from core.
extern crate greece as greece_core;

mod assets;
mod catalog;
mod controls;
mod demos;
mod frame;
mod overview;
mod route;
mod state;

use greece::ui::i18n::{EN_US_FTL, PSEUDO_LOCALE, pseudo_locale_source, register_ftl};
use greece::{App, Theme};

/// The gallery's own strings, one file per demo group.
const GALLERY_FTL: &[&str] = &[
    include_str!("../locales/en-US/gallery.ftl"),
    include_str!("../locales/en-US/layers.ftl"),
    include_str!("../locales/en-US/layout.ftl"),
    include_str!("../locales/en-US/motion.ftl"),
    include_str!("../locales/en-US/scroll.ftl"),
    include_str!("../locales/en-US/lists.ftl"),
    include_str!("../locales/en-US/buttons.ftl"),
    include_str!("../locales/en-US/toggles.ftl"),
    include_str!("../locales/en-US/text_entry.ftl"),
    include_str!("../locales/en-US/slider.ftl"),
    include_str!("../locales/en-US/overlays.ftl"),
    include_str!("../locales/en-US/modal.ftl"),
    include_str!("../locales/en-US/selects.ftl"),
    include_str!("../locales/en-US/feedback.ftl"),
    include_str!("../locales/en-US/structure.ftl"),
    include_str!("../locales/en-US/text.ftl"),
    include_str!("../locales/en-US/data.ftl"),
    include_str!("../locales/en-US/interaction.ftl"),
    include_str!("../locales/en-US/formatting.ftl"),
    include_str!("../locales/en-US/window_controls.ftl"),
    include_str!("../locales/en-US/settings.ftl"),
    include_str!("../locales/en-US/shells.ftl"),
];

/// Registers the gallery strings and the generated `en-XA` pseudo-locale.
fn register_strings() {
    let mut en_us = String::from(EN_US_FTL);
    for source in GALLERY_FTL {
        en_us.push('\n');
        en_us.push_str(source);
    }
    register_ftl("en-US", &en_us).expect("gallery en-US strings must be valid");
    register_ftl(PSEUDO_LOCALE, &pseudo_locale_source(&en_us))
        .expect("generated pseudo-locale must be valid");
}

fn main() {
    register_strings();
    let app = App::new("dev.greece.gallery")
        .title("Greece gallery")
        .theme(|cx| Theme::dark().register(cx))
        .persisted::<demos::settings::GalleryPrefs>()
        .initial(route::Route::Overview);
    route::register(app).run_with(gpui_platform::application().with_assets(assets::GalleryAssets));
}
