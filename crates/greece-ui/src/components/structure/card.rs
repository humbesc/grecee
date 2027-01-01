//! A generic surface with optional media, text and actions.
//!
//! Single responsibility: arrange a surface from slots (media, eyebrow, title,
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

use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, ElementId, MouseButton, Pixels, Role, Window, div, px};

use crate::interactive::{Interaction, interactive};
use crate::motion::{FrameClock, MotionSettings, PressScale, PressStrength};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// Where the press scale is kept between frames.
struct PressState {
    scale: PressScale,
    clock: FrameClock,
}

type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A card.
#[derive(IntoElement)]
pub struct Card {
    id: ElementId,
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
    on_click: Option<Click>,
    children: Vec<AnyElement>,
}

impl Card {
    /// Creates an empty card with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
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
            on_click: None,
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

    /// Makes the card clickable.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Card {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let clickable = self.on_click.is_some();
        // The scale needs a known footprint, so only a tile or circle has it.
        let press = (clickable && self.tile.is_some()).then(|| {
            let press_ms = cx.theme().metrics.motion.press_ms;
            window.use_keyed_state((self.id.clone(), "press"), cx, move |_, _| PressState {
                scale: PressScale::new(PressStrength::Card, press_ms),
                clock: FrameClock::new(),
            })
        });
        let scale_now = press.as_ref().map(|state| {
            let motion = MotionSettings::from_app(cx);
            state.update(cx, |s, _| {
                let dt = s.clock.tick(Instant::now());
                s.scale.advance(dt, &motion);
                s.scale.request_frame(window);
                s.scale
            })
        });

        let theme = cx.theme();
        let metrics = &theme.metrics;
        let title = self.title.as_ref().map(Msg::resolve);
        let label = title
            .clone()
            .unwrap_or_else(|| Msg::key("greece-card-label").resolve());
        let group = SharedGroup::of(&self.id);
        let radius = if self.circle {
            metrics.radius_full
        } else {
            metrics.radius_md
        };
        let mut base = div()
            .group(group.0.clone())
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .gap(px(metrics.spacing_2))
            .rounded(px(radius))
            .border(px(metrics.border_width))
            .border_color(if self.selected {
                theme.accent
            } else {
                theme.border
            })
            .bg(theme.surface)
            .text_size(px(metrics.font_size_md))
            .text_color(theme.text_primary);
        if let Some(width) = self.tile {
            base = base.flex_none();
            base = match &scale_now {
                Some(scale) => scale.apply(base, width.as_f32(), width.as_f32()),
                None => base.size(width),
            };
            if self.circle {
                base = base.items_center().justify_center();
            }
        }

        let mut root = interactive(
            base,
            Interaction {
                id: self.id.clone(),
                role: if clickable { Role::Button } else { Role::Group },
                label,
                disabled: false,
                focus: None,
                focusable: clickable,
            },
        )
        .aria_selected(self.selected)
        .focus_visible(|s| s.border_color(theme.border_focused));

        if let Some(on_click) = self.on_click {
            let (down, up, up_out) = (press.clone(), press.clone(), press);
            let set = |state: Option<gpui::Entity<PressState>>, pressed: bool, cx: &mut App| {
                if let Some(state) = state {
                    state.update(cx, |s, _| s.scale.set_pressed(pressed));
                }
            };
            root = root
                .cursor_pointer()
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
                .on_click(move |event, window, cx| on_click(event, window, cx));
        }

        if self.skeleton {
            let bar = |width: f32| {
                div()
                    .h(px(metrics.font_size_md))
                    .w(px(width))
                    .rounded(px(metrics.radius_sm))
                    .bg(theme.surface_hover)
            };
            // shortcut: the bars do not pulse, upgrade when `Skeleton` (agent 13) lands.
            return root
                .p(px(metrics.spacing_3))
                .child(bar(metrics.control_height_lg * 3.0))
                .child(bar(metrics.control_height_lg * 2.0));
        }

        if let Some(media) = self.media {
            root = root.child(div().w_full().flex_none().overflow_hidden().child(media));
        }
        let mut text = div().flex().flex_col().min_w_0();
        if let Some(eyebrow) = self.eyebrow {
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
        if let Some(action) = self.action {
            head = head.child(div().flex_none().child(action));
        }
        if let Some(action) = self.collapsed_action {
            head = head.child(
                div()
                    .flex_none()
                    .invisible()
                    .group_hover(group.0.clone(), |s| s.visible())
                    .child(action),
            );
        }
        text = text.child(head);
        if let Some(description) = self.description {
            text = text.child(
                div()
                    .text_size(px(metrics.font_size_sm))
                    .text_color(theme.text_secondary)
                    .child(description.resolve()),
            );
        }
        root = root.child(
            div()
                .px(px(metrics.spacing_3))
                .pb(px(metrics.spacing_3))
                .child(text),
        );
        root.children(self.children)
    }
}

/// The hover group name of one card.
struct SharedGroup(gpui::SharedString);

impl SharedGroup {
    fn of(id: &ElementId) -> Self {
        Self(format!("greece-card-{id}").into())
    }
}
