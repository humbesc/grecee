//! Shared demo helpers (plan section 14.4).
//!
//! Responsibility: the frames every demo is drawn in, so demos stay small and
//! look alike. All visible text is a `Msg`.

#![allow(dead_code)]

use greece::gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, ViewElement,
    Window, div, px,
};
use greece::{Breakpoints, Msg, Room, ThemeContextExt as _};

use crate::catalog::Status;

/// Implements `IntoElement` for a `RenderOnce` type. `#[derive(IntoElement)]`
/// names the `gpui` crate directly, which the gallery does not depend on.
macro_rules! render_once {
    ($($ty:ty),+ $(,)?) => {$(
        impl IntoElement for $ty {
            type Element = ViewElement<Self>;

            fn into_element(self) -> Self::Element {
                ViewElement::new(self)
            }
        }
    )+};
}

/// Smallest width, in logical pixels, of each width step with the default breakpoints.
pub fn room_min_width(room: Room) -> f32 {
    let bp = Breakpoints::default();
    match room {
        Room::Tiny => bp.tiny,
        Room::Narrow => bp.narrow,
        Room::Regular => bp.regular,
        Room::Wide => bp.wide,
        Room::Spacious => bp.spacious,
        Room::Grand => bp.grand,
    }
}

/// A titled block with one or more demos.
pub struct DemoSection {
    title: Msg,
    description: Option<Msg>,
    children: Vec<AnyElement>,
}

impl DemoSection {
    /// Creates a section with a title message.
    pub fn new(title: impl Into<Msg>) -> Self {
        Self {
            title: title.into(),
            description: None,
            children: Vec::new(),
        }
    }

    /// Adds a description message.
    pub fn description(mut self, description: impl Into<Msg>) -> Self {
        self.description = Some(description.into());
        self
    }
}

impl ParentElement for DemoSection {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DemoSection {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        div()
            .flex()
            .flex_col()
            .gap(px(metrics.spacing_3))
            .child(
                div()
                    .text_size(px(metrics.font_size_xl))
                    .text_color(theme.text_primary)
                    .child(self.title.resolve()),
            )
            .children(self.description.map(|description| {
                div()
                    .text_color(theme.text_secondary)
                    .child(description.resolve())
            }))
            .children(self.children)
    }
}

/// A framed stage for one component, with its name and catalogue status.
///
/// The per-frame "disabled" toggle of the plan needs state; demos that want
/// it pass `disabled` through [`StateRow`] until a stateful frame is added.
pub struct DemoFrame {
    name: SharedString,
    status: Status,
    children: Vec<AnyElement>,
}

impl DemoFrame {
    /// Creates a frame for the component `name`.
    pub fn new(name: impl Into<SharedString>, status: Status) -> Self {
        Self {
            name: name.into(),
            status,
            children: Vec::new(),
        }
    }
}

impl ParentElement for DemoFrame {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DemoFrame {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        div()
            .flex()
            .flex_col()
            .gap(px(metrics.spacing_2))
            .p(px(metrics.spacing_3))
            .bg(theme.surface)
            .border(px(metrics.border_width))
            .border_color(theme.border)
            .rounded(px(metrics.radius_md))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .text_size(px(metrics.font_size_md))
                    .child(div().text_color(theme.text_primary).child(self.name))
                    .child(
                        div()
                            .text_color(theme.text_secondary)
                            .text_size(px(metrics.font_size_sm))
                            .child(Msg::key(self.status.key()).resolve()),
                    ),
            )
            .children(self.children)
    }
}

/// Lays a component out in all its states side by side.
pub struct StateRow {
    states: Vec<(Msg, AnyElement)>,
}

impl StateRow {
    /// Creates an empty row.
    pub fn new() -> Self {
        Self { states: Vec::new() }
    }

    /// Adds one state: a label message and the component drawn in that state.
    pub fn state(mut self, label: impl Into<Msg>, element: impl IntoElement) -> Self {
        self.states.push((label.into(), element.into_any_element()));
        self
    }
}

impl RenderOnce for StateRow {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(metrics.spacing_4))
            .children(self.states.into_iter().map(|(label, element)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(metrics.spacing_1))
                    .child(
                        div()
                            .text_size(px(metrics.font_size_xs))
                            .text_color(theme.text_secondary)
                            .child(label.resolve()),
                    )
                    .child(element)
            }))
    }
}

/// A container whose width is the minimum of one of the six steps, so a
/// responsive component can be checked without resizing the window.
pub struct WidthProbe {
    step: Room,
    children: Vec<AnyElement>,
}

impl WidthProbe {
    /// Creates a probe at the minimum width of `step`.
    pub fn new(step: Room) -> Self {
        Self {
            step,
            children: Vec::new(),
        }
    }
}

impl ParentElement for WidthProbe {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for WidthProbe {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let width = room_min_width(self.step);
        div()
            .flex()
            .flex_col()
            .gap(px(metrics.spacing_1))
            .child(
                div()
                    .text_size(px(metrics.font_size_xs))
                    .text_color(theme.text_secondary)
                    .child(
                        Msg::key("gallery-width-probe")
                            .arg("step", format!("{:?} ({width} px)", self.step))
                            .resolve(),
                    ),
            )
            .child(
                div()
                    .w(px(width.max(metrics.min_content_width)))
                    .max_w_full()
                    .border(px(metrics.border_width))
                    .border_color(theme.border)
                    .children(self.children),
            )
    }
}

/// A busy background behind the component, for checking translucent and
/// frosted layers. Built from theme colors so it follows the theme.
pub struct SurfaceStage {
    children: Vec<AnyElement>,
}

impl SurfaceStage {
    /// Creates an empty stage.
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
        }
    }
}

impl ParentElement for SurfaceStage {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SurfaceStage {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let stripes = [
            theme.accent,
            theme.destructive,
            theme.success,
            theme.warning,
        ];
        div()
            .relative()
            .rounded(px(metrics.radius_md))
            .overflow_hidden()
            .child(
                div().absolute().size_full().flex().flex_row().children(
                    stripes
                        .into_iter()
                        .map(|color| div().flex_1().h_full().bg(color)),
                ),
            )
            .child(
                div()
                    .relative()
                    .p(px(metrics.spacing_4))
                    .children(self.children),
            )
    }
}

/// A short line explaining what to look for in a demo.
pub struct Note {
    text: Msg,
}

impl Note {
    /// Creates a note from a message.
    pub fn new(text: impl Into<Msg>) -> Self {
        Self { text: text.into() }
    }
}

impl RenderOnce for Note {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .text_size(px(theme.metrics.font_size_sm))
            .text_color(theme.text_secondary)
            .child(self.text.resolve())
    }
}

/// The demo shown for a component that is still `Planned`.
pub fn placeholder() -> Note {
    Note::new("gallery-placeholder")
}

render_once!(
    DemoSection,
    DemoFrame,
    StateRow,
    WidthProbe,
    SurfaceStage,
    Note
);
