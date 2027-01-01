//! The global controls shown in the footing (plan section 14.3).
//!
//! Responsibility: change the whole app from one place. Theme, scale,
//! rounding, row size, opacity, blur and motion come from the shared
//! `AppearanceSettingsPanel`; locale and the live readout sit beside it.

use greece::gpui::{
    App, AppContext as _, Context, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use greece::ui::i18n::{PSEUDO_LOCALE, set_locale};
use greece::{
    AppearanceSettings, AppearanceSettingsPanel, BarContent, Button, ButtonVariant,
    GpuiContextExt as _, Msg, Placement, Popover, Popovers, ThemeContextExt as _,
};

/// The footing content every gallery screen shows.
pub fn footing(cx: &mut App) -> BarContent {
    let controls = cx.new(|_| GlobalControls {
        value: AppearanceSettings::default(),
        popovers: Popovers::new(),
    });
    BarContent::new().center(controls)
}

/// The settings value, the popover group that shows the panel, and the readout.
struct GlobalControls {
    value: AppearanceSettings,
    popovers: Popovers,
}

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
        let this = cx.entity();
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
            .child({
                let group = self.popovers.clone();
                let toggle = group.clone();
                let dismiss = group.clone();
                let this = this.clone();
                Popover::new("gallery-appearance")
                    .group(&group)
                    .placement(Placement::TopStart)
                    .on_dismiss(move |window, _| dismiss.close(window))
                    .trigger(
                        Button::new(
                            "gallery-appearance-button",
                            Msg::key("gallery-appearance").resolve(),
                        )
                        .variant(ButtonVariant::Outline)
                        .on_click(move |_, window, _| toggle.toggle("gallery-appearance", window)),
                    )
                    .content(
                        AppearanceSettingsPanel::new("gallery-appearance-panel", self.value)
                            .on_change(move |next, _, cx| {
                                next.apply(cx);
                                this.update(cx, |c, cx| {
                                    c.value = next;
                                    cx.notify();
                                });
                            }),
                    )
            })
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
