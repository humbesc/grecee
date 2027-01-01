//! Routes and screens: one route per demo group, plus the overview.
//!
//! Frozen after Step 0. The macro below declares the route enum, one screen
//! per group and the registration list, so adding a group is one row.

use greece::gpui::{
    App, AppContext as _, Context, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, div, px,
};
use greece::{BarContent, Msg, Screen, ScrollArea, ThemeContextExt as _};

use crate::catalog::{self, Group};
use crate::controls;
use crate::frame::{DemoFrame, DemoSection};
use crate::overview::Overview;

/// A demo page: the group title and one frame per catalogue entry.
fn group_page(group: Group, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let theme = cx.theme().clone();
    let metrics = &theme.metrics;
    let frames: Vec<_> = catalog::of_group(group)
        .into_iter()
        .map(|entry| DemoFrame::new(entry.name, entry.status).child((entry.demo)(window, cx)))
        .collect();
    ScrollArea::new(SharedString::from(format!("gallery-scroll-{}", group.slug())))
        .size_full()
        .bg(theme.background)
        .text_color(theme.text_primary)
        .child(
            div().p(px(metrics.spacing_4)).child(
                DemoSection::new(group.title())
                    .description(group.description())
                    .children(frames),
            ),
        )
}

macro_rules! gallery_routes {
    ($( $variant:ident => $screen:ident, $module:ident; )*) => {
        /// One variant per screen.
        #[derive(Clone, Debug, PartialEq, Eq, greece::Route)]
        pub enum Route {
            /// The status board.
            Overview,
            $(
                #[doc = concat!("The `", stringify!($module), "` demo group.")]
                $variant,
            )*
        }

        /// The status board screen.
        #[derive(Default, greece::macros::Screen)]
        #[screen(route = Route::Overview)]
        pub struct OverviewScreen {
            overview: Option<greece::gpui::Entity<Overview>>,
        }

        impl Screen for OverviewScreen {
            type Route = Route;

            fn init(&mut self, cx: &mut Context<Self>) {
                self.overview = Some(cx.new(|_| Overview::default()));
            }

            fn footing(&mut self, cx: &mut Context<Self>) -> BarContent {
                controls::footing(cx)
            }
        }

        impl Render for OverviewScreen {
            fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
                div().size_full().children(self.overview.clone())
            }
        }

        $(
            #[doc = concat!("Screen of the `", stringify!($module), "` group.")]
            #[derive(Default, greece::macros::Screen)]
            #[screen(route = Route::$variant)]
            pub struct $screen;

            impl Screen for $screen {
                type Route = Route;

                fn footing(&mut self, cx: &mut Context<Self>) -> BarContent {
                    controls::footing(cx)
                }
            }

            impl Render for $screen {
                fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                    group_page(Group::$variant, window, cx)
                }
            }
        )*

        /// Registers every screen with its nav entry.
        pub fn register(app: greece::App) -> greece::App {
            let app = app.route_with::<OverviewScreen>(
                OverviewScreen::screen_reg()
                    .nav(Msg::key("gallery-overview").resolve(), "icons/overview.svg"),
            );
            $(
                let app = app.route_with::<$screen>(
                    $screen::screen_reg().nav(
                        Group::$variant.title().resolve(),
                        concat!("icons/", stringify!($module), ".svg"),
                    ),
                );
            )*
            app
        }
    };
}

gallery_routes! {
    Layers => LayersScreen, layers;
    Layout => LayoutScreen, layout;
    Motion => MotionScreen, motion;
    Scroll => ScrollScreen, scroll;
    Lists => ListsScreen, lists;
    Buttons => ButtonsScreen, buttons;
    Toggles => TogglesScreen, toggles;
    TextEntry => TextEntryScreen, text_entry;
    Slider => SliderScreen, slider;
    Overlays => OverlaysScreen, overlays;
    Modal => ModalScreen, modal;
    Selects => SelectsScreen, selects;
    Feedback => FeedbackScreen, feedback;
    Structure => StructureScreen, structure;
    Text => TextScreen, text;
    Data => DataScreen, data;
    Interaction => InteractionScreen, interaction;
    Formatting => FormattingScreen, formatting;
    WindowControls => WindowControlsScreen, window_controls;
    Settings => SettingsScreen, settings;
    Shells => ShellsScreen, shells;
}
