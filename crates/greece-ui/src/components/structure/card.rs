//! A generic surface with optional media, text and actions.
//!
//! Responsibility: arrange a surface from slots (media, eyebrow, title,
//! description, action) and make it clickable. It knows nothing about what the
//! media is: the caller passes any element.
//!
//! Layer: `surface`. States: default, hover (`row_hover` layer), pressed
//! (`row_active` layer and, for a tile or circle, a small scale-down that
//! jumps when motion is reduced), focus-visible, selected, and skeleton
//! (grey bars in place of the content). A tile is a square of a given width,
//! a circle is a round tile. The collapsed action shows only while the
//! pointer is over the card.
//!
//! Keyboard: a clickable card is a tab stop. Enter or Space activates it.
//!
//! ```ignore
//! Card::new("album")
//!     .title(Msg::literal("Blue Hour"))
//!     .description(Msg::literal("12 tracks"))
//!     .media(cover)
//!     .on_click(|_, _window, _cx| { /* open */ })
//! ```

use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Div, ElementId, Entity, MouseButton, Pixels, Role, SharedString,
    StyleRefinement, Window, div, px,
};

use crate::Block;
use crate::blocks::levels::TabStop;
use crate::blocks::prelude::*;
use crate::components::style::StateStyle;
use crate::motion::{FrameClock, MotionSettings, PressScale, PressStrength};
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

/// Where the press scale is kept between frames.
struct PressState {
    scale: PressScale,
    clock: FrameClock,
}

/// A card.
#[derive(IntoElement, Block)]
#[block(level = Pressable)]
pub struct Card {
    base: PressData,
    media: Option<AnyElement>,
    eyebrow: Option<Msg>,
    title: Option<Msg>,
    description: Option<Msg>,
    action: Option<AnyElement>,
    collapsed_action: Option<AnyElement>,
    tile: Option<Pixels>,
    circle: bool,
    selected: bool,
    skeleton: bool,
    children: Vec<AnyElement>,
}

impl Card {
    /// Creates an empty card with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        let mut base = PressData::new(ControlData::new(id, Role::Group));
        base.control.frame.layer = Layer::Surface;
        Self {
            base,
            media: None,
            eyebrow: None,
            title: None,
            description: None,
            action: None,
            collapsed_action: None,
            tile: None,
            circle: false,
            selected: false,
            skeleton: false,
            children: Vec::new(),
        }
    }

    /// Sets the media slot, drawn above the text.
    pub fn media(mut self, media: impl IntoElement) -> Self {
        self.media = Some(media.into_any_element());
        self
    }

    /// Sets the small line above the title.
    pub fn eyebrow(mut self, eyebrow: impl Into<Msg>) -> Self {
        self.eyebrow = Some(eyebrow.into());
        self
    }

    /// Sets the title, which is also the accessible name.
    pub fn title(mut self, title: impl Into<Msg>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the line under the title.
    pub fn description(mut self, description: impl Into<Msg>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the action slot, always shown at the end of the title row.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    /// Sets an action that shows only while the pointer is over the card.
    pub fn collapsed_action(mut self, action: impl IntoElement) -> Self {
        self.collapsed_action = Some(action.into_any_element());
        self
    }

    /// Makes the card a square of `width`.
    pub fn tile(mut self, width: Pixels) -> Self {
        self.tile = Some(width);
        self
    }

    /// Makes the card a circle. Give it a size with [`Card::tile`].
    pub fn circle(mut self) -> Self {
        self.circle = true;
        self
    }

    /// Marks the card as chosen.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Draws grey bars instead of the content.
    pub fn skeleton(mut self, skeleton: bool) -> Self {
        self.skeleton = skeleton;
        self
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Card {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let press = self.press_state(window, cx);
        let scale_now = press_scale_now(press.as_ref(), window, cx);
        let theme = &cx.theme().clone();
        let title = self.title.as_ref().map(Msg::resolve);
        let label = title
            .clone()
            .unwrap_or_else(|| Msg::key("greece-card-label").resolve());
        let group = SharedGroup::of(&self.base.control.id);
        let on_click = self.base.on_click.take();
        let clickable = on_click.is_some();
        let control = &mut self.base.control;
        control.role = if clickable { Role::Button } else { Role::Group };
        control.name = Some(Msg::literal(label));
        if !clickable {
            control.tab_stop = TabStop::Skip;
        }
        control.frame.shape = Shape::new(
            if self.circle {
                Radius::Full
            } else {
                Radius::Md
            },
            Border::Hairline,
        );
        control.states = StateStyle::new()
            .default(
                StyleRefinement::default()
                    .border(px(theme.metrics.border_width))
                    .border_color(if self.selected {
                        theme.accent
                    } else {
                        theme.border
                    }),
            )
            .overlay(&control.states);
        let surface = self.surface(theme, scale_now.as_ref(), &group);
        let mut root = self
            .base
            .control
            .wire(surface, window, cx)
            .aria_selected(self.selected);

        if let Some(on_click) = on_click {
            root = with_click(root, on_click, press, theme);
        }
        if self.skeleton {
            return skeleton(root, theme);
        }
        if let Some(media) = self.media.take() {
            root = root.child(div().w_full().flex_none().overflow_hidden().child(media));
        }
        let text = self.text_block(title, theme, &group);
        root = root.child(
            div()
                .px(px(theme.metrics.spacing_3))
                .pb(px(theme.metrics.spacing_3))
                .child(text),
        );
        root.children(self.children)
    }
}

impl Card {
    /// The press-scale state; only a clickable tile or circle has one, since
    /// the scale needs a known footprint.
    fn press_state(&self, window: &mut Window, cx: &mut App) -> Option<Entity<PressState>> {
        (self.base.on_click.is_some() && self.tile.is_some()).then(|| {
            let press_ms = cx.theme().metrics.motion.press_ms;
            window.use_keyed_state((self.base.control.id.clone(), "press"), cx, move |_, _| {
                PressState {
                    scale: PressScale::new(PressStrength::Card, press_ms),
                    clock: FrameClock::new(),
                }
            })
        })
    }

    /// The bare surface: flex column, border, fill and tile size.
    fn surface(&self, theme: &Theme, scale: Option<&PressScale>, group: &SharedGroup) -> Div {
        let metrics = &theme.metrics;
        let mut base = div()
            .group(group.0.clone())
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .gap(px(metrics.spacing_2))
            .text_size(px(metrics.font_size_md));
        if let Some(width) = self.tile {
            base = base.flex_none();
            base = match scale {
                Some(scale) => scale.apply(base, width.as_f32(), width.as_f32()),
                None => base.size(width),
            };
            if self.circle {
                base = base.items_center().justify_center();
            }
        }
        base
    }

    /// Eyebrow, title row (with actions) and description.
    fn text_block(
        &mut self,
        title: Option<SharedString>,
        theme: &Theme,
        group: &SharedGroup,
    ) -> Div {
        let metrics = &theme.metrics;
        let mut text = div().flex().flex_col().min_w_0();
        if let Some(eyebrow) = self.eyebrow.take() {
            text = text.child(
                div()
                    .text_size(px(metrics.font_size_xs))
                    .text_color(theme.text_secondary)
                    .child(eyebrow.resolve()),
            );
        }
        let mut head = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_2));
        if let Some(title) = title {
            head = head.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(title),
            );
        }
        if let Some(action) = self.action.take() {
            head = head.child(div().flex_none().child(action));
        }
        if let Some(action) = self.collapsed_action.take() {
            head = head.child(
                div()
                    .flex_none()
                    .invisible()
                    .group_hover(group.0.clone(), |s| s.visible())
                    .child(action),
            );
        }
        text = text.child(head);
        if let Some(description) = self.description.take() {
            text = text.child(
                div()
                    .text_size(px(metrics.font_size_sm))
                    .text_color(theme.text_secondary)
                    .child(description.resolve()),
            );
        }
        text
    }
}

/// Advances the press scale by one frame and returns its current value.
fn press_scale_now(
    press: Option<&Entity<PressState>>,
    window: &mut Window,
    cx: &mut App,
) -> Option<PressScale> {
    press.map(|state| {
        let motion = MotionSettings::from_app(cx);
        state.update(cx, |s, _| {
            let dt = s.clock.tick(Instant::now());
            s.scale.advance(dt, &motion);
            s.scale.request_frame(window);
            s.scale
        })
    })
}

/// Adds the pointer feel and the click handler of a clickable card.
fn with_click<E: StatefulInteractiveElement + Styled>(
    root: E,
    on_click: ClickCallback,
    press: Option<Entity<PressState>>,
    theme: &Theme,
) -> E {
    let (down, up, up_out) = (press.clone(), press.clone(), press);
    let set = |state: Option<Entity<PressState>>, pressed: bool, cx: &mut App| {
        if let Some(state) = state {
            state.update(cx, |s, _| s.scale.set_pressed(pressed));
        }
    };
    root.cursor_pointer()
        .hover(|s| s.bg(theme.surface.blend(theme.row_hover)))
        .active(|s| s.bg(theme.surface.blend(theme.row_active)))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            set(down.clone(), true, cx);
            window.refresh();
        })
        .on_mouse_up(MouseButton::Left, move |_, window, cx| {
            set(up.clone(), false, cx);
            window.refresh();
        })
        .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
            set(up_out.clone(), false, cx);
            window.refresh();
        })
        .on_click(move |event, window, cx| on_click(event, window, cx))
}

/// Two grey bars in place of the content.
// shortcut: the bars do not pulse, upgrade when `Skeleton` (agent 13) lands.
fn skeleton<E: ParentElement + Styled>(root: E, theme: &Theme) -> E {
    let metrics = &theme.metrics;
    let bar = |width: f32| {
        div()
            .h(px(metrics.font_size_md))
            .w(px(width))
            .rounded(px(metrics.radius_sm))
            .bg(theme.surface_hover)
    };
    root.p(px(metrics.spacing_3))
        .child(bar(metrics.control_height_lg * 3.0))
        .child(bar(metrics.control_height_lg * 2.0))
}

/// The hover group name of one card.
struct SharedGroup(gpui::SharedString);

impl SharedGroup {
    fn of(id: &ElementId) -> Self {
        Self(format!("greece-card-{id}").into())
    }
}
