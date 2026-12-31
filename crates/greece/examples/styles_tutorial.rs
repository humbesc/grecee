use greece::gpui::{
    App as GpuiApp, AppContext, Context, IntoElement, ParentElement, Refineable, Render,
    StyleRefinement, Styled, Window, div, px,
};
use greece::{App, Button, ButtonVariant, Screen, StateStyle, Theme, ThemeContextExt};

fn with_refinement<E: Styled>(mut element: E, refinement: &StyleRefinement) -> E {
    element.style().refine(refinement);
    element
}

trait AppLayoutExt: Styled + Sized {
    fn card_layout(self) -> Self {
        self.flex()
            .flex_col()
            .gap(px(12.))
            .p(px(16.))
            .rounded(px(12.))
    }

    fn action_row(self) -> Self {
        self.flex().flex_row().items_center().gap(px(8.))
    }
}

impl<T: Styled> AppLayoutExt for T {}

fn theme_card_style(cx: &GpuiApp) -> StyleRefinement {
    let theme = cx.theme();
    let metrics = cx.metrics();

    let mut base = StyleRefinement::default()
        .bg(theme.surface)
        .text_color(theme.text_primary)
        .p(metrics.spacing_px(4))
        .rounded(px(metrics.radius_lg));

    let outline = StyleRefinement::default()
        .border(px(metrics.border_width))
        .border_color(theme.border);

    base.refine(&outline);
    base
}

fn themed_panel<E: Styled>(element: E, cx: &GpuiApp) -> E {
    let theme = cx.theme();
    let metrics = cx.metrics();

    element
        .bg(theme.surface)
        .text_color(theme.text_primary)
        .p(metrics.spacing_px(4))
        .rounded(px(metrics.radius_lg))
}

fn action_states(cx: &GpuiApp) -> StateStyle {
    let theme = cx.theme();

    StateStyle::new()
        .default(
            StyleRefinement::default()
                .bg(theme.accent)
                .text_color(theme.accent_foreground)
                .border_color(theme.accent),
        )
        .hover(
            StyleRefinement::default()
                .bg(theme.accent_hover)
                .border_color(theme.accent_hover),
        )
        .pressed(
            StyleRefinement::default()
                .bg(theme.accent_hover)
                .border_color(theme.accent_hover),
        )
        .disabled(
            StyleRefinement::default()
                .bg(theme.surface_hover)
                .text_color(theme.text_disabled)
                .border_color(theme.border),
        )
}

fn save_button(cx: &GpuiApp) -> Button {
    Button::new("save", "Guardar")
        .variant(ButtonVariant::Primary)
        .style(action_states(cx))
        .on_click(|_, _, _| {})
}

fn disabled_save_button(cx: &GpuiApp) -> Button {
    Button::new("save-disabled", "Guardado")
        .style(action_states(cx))
        .disabled(true)
}

#[derive(Clone, Debug, PartialEq, Eq, greece::Route)]
enum AppRoute {
    Home,
}

#[derive(Default, greece::macros::Screen)]
#[screen(route = AppRoute::Home)]
struct HomeScreen;

impl Screen for HomeScreen {
    type Route = AppRoute;
}

impl Render for HomeScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let summary = with_refinement(
            div()
                .card_layout()
                .child("Los estilos se componen, no se copian."),
            &theme_card_style(cx),
        );

        let actions = div()
            .action_row()
            .child(save_button(cx))
            .child(disabled_save_button(cx));

        themed_panel(div(), cx).child(summary).child(actions)
    }
}

fn main() {
    App::new("dev.example.styles")
        .title("Estilos reutilizables")
        .theme(|cx| Theme::dark().register(cx))
        .initial(AppRoute::Home)
        .route_with::<HomeScreen>(HomeScreen::screen_reg())
        .run();
}
