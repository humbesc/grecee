//! A small label or icon mark.
//!
//! Responsibility: draw a compact tag: text, an icon, or an outlined flag
//! such as an "E" for explicit content. Layer: `control` tint for the neutral
//! badge, the kind's color at low strength otherwise. Role: a label named by
//! its text, or by the message given to [`Badge::aria_label`] for an icon.
//! A badge is not interactive.
//!
//! ```ignore
//! Badge::new("count", Msg::literal("12")).kind(FeedbackKind::Error)
//! Badge::new("explicit", Msg::literal("E")).flag().aria_label("explicit-label")
//! ```

use gpui::prelude::*;
use gpui::{App, ElementId, Role, Window, div, px, svg, transparent_black};

use super::kind::FeedbackKind;
use crate::blocks::{Border, FrameData, Layer, Radius, Shape, Size};
use crate::components::IconSource;
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// How much of the kind's color fills a kind badge.
const TINT: f32 = 0.16;

/// A compact label or icon mark.
#[derive(IntoElement, crate::Block)]
#[block(level = Frame)]
pub struct Badge {
    base: FrameData,
    id: ElementId,
    label: Msg,
    aria_label: Option<Msg>,
    kind: Option<FeedbackKind>,
    icon: Option<IconSource>,
    flag: bool,
}

impl Badge {
    /// Creates a text badge with a stable id.
    pub fn new(id: impl Into<ElementId>, label: impl Into<Msg>) -> Self {
        let base = FrameData {
            layer: Layer::Control,
            shape: Shape::new(Radius::Full, Border::None),
            size: Size::Sm,
            ..FrameData::default()
        };
        Self {
            base,
            id: id.into(),
            label: label.into(),
            aria_label: None,
            kind: None,
            icon: None,
            flag: false,
        }
    }

    /// Colors the badge by kind. The default is neutral.
    pub fn kind(mut self, kind: FeedbackKind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// Shows a path icon before the text.
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Draws an outlined flag instead of a filled tag.
    pub fn flag(mut self) -> Self {
        self.flag = true;
        self.base.shape = Shape::new(Radius::Sm, Border::Hairline);
        self
    }

    /// Sets a spoken name when the visible text is short, such as "E".
    pub fn aria_label(mut self, label: impl Into<Msg>) -> Self {
        self.aria_label = Some(label.into());
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let text = self.label.resolve();
        let spoken = self
            .aria_label
            .map_or_else(|| text.clone(), |m| m.resolve());
        let color = self.kind.map(|kind| kind.color(theme));
        let ink = color.unwrap_or(theme.text_secondary);
        // Later calls win over the layer: the fill and ink below are the badge's own.
        let base = self
            .base
            .paint(div(), theme, cx)
            .id(self.id.clone())
            .accessibility_id(self.id.to_string())
            .role(Role::Label)
            .aria_label(spoken)
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(metrics.spacing_1))
            .px(px(metrics.spacing_2))
            .h(px(self.base.size.height(theme)))
            .text_size(px(metrics.font_size_xs))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(ink);
        let base = if self.flag {
            base.bg(transparent_black()).border_color(ink)
        } else {
            base.bg(color.map_or(theme.control_quiet, |c| c.opacity(TINT)))
        };
        base.children(self.icon.map(|icon| {
            match icon {
                IconSource::SvgPath(path) => svg()
                    .path(path)
                    .size(px(metrics.icon_size_sm))
                    .text_color(ink)
                    .into_any_element(),
                IconSource::Image(source) => gpui::img(source)
                    .size(px(metrics.icon_size_sm))
                    .into_any_element(),
            }
        }))
        .child(text)
    }
}
