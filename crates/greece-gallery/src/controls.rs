//! The global controls shown in the footing (plan section 14.3).
//!
//! Responsibility: change the whole app from one place. Step 0 ships theme,
//! locale and the live readout, built from components that exist today.

use greece::gpui::{
    App, AppContext as _, Context, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use greece::ui::i18n::{PSEUDO_LOCALE, set_locale};
use greece::{
    BarContent, Button, ButtonVariant, GpuiContextExt as _, Msg, Theme, ThemeContextExt as _,
};

/// The footing content every gallery screen shows.
pub fn footing(cx: &mut App) -> BarContent {
    let controls = cx.new(|_| GlobalControls);
    BarContent::new().center(controls)
}

/// Theme and locale switches and the width readout.
struct GlobalControls;

fn locale_button(id: &'static str, label: &'static str, locale: &'static str) -> Button {
    Button::new(id, Msg::key(label).resolve())
        .variant(ButtonVariant::Outline)
        .on_click(move |_, _, cx| {
            if let Err(error) = set_locale(locale) {
                eprintln!("gallery: cannot switch to {locale}: {error}");
            }
            cx.refresh_windows();
        })
}

impl Render for GlobalControls {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let layout = cx.layout();
        let readout = Msg::key("gallery-readout")
            .arg("room", format!("{:?}", layout.room))
            .arg("app_width", format!("{:?}", layout.app_width))
            .arg("width", format!("{:.0}", layout.content_width.as_f32()))
            .resolve();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_2))
            .child(
                Button::new(
                    "gallery-theme-light",
                    Msg::key("gallery-theme-light").resolve(),
                )
                .variant(ButtonVariant::Outline)
                .on_click(|_, _, cx| cx.set_theme(Theme::light())),
            )
            .child(
                Button::new(
                    "gallery-theme-dark",
                    Msg::key("gallery-theme-dark").resolve(),
                )
                .variant(ButtonVariant::Outline)
                .on_click(|_, _, cx| cx.set_theme(Theme::dark())),
            )
            .child(locale_button(
                "gallery-locale-en-us",
                "gallery-locale-en-us",
                "en-US",
            ))
            .child(locale_button(
                "gallery-locale-en-xa",
                "gallery-locale-en-xa",
                PSEUDO_LOCALE,
            ))
            .child(
                div()
                    .text_size(px(metrics.font_size_sm))
                    .text_color(theme.text_secondary)
                    .child(readout),
            )
    }
}
