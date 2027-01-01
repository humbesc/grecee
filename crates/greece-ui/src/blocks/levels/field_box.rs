//! Level `field_box`: the bordered box of a text field (design 2.7, D1).

use gpui::prelude::*;
use gpui::{AnyElement, App, Div, Stateful, StyleRefinement, Window, div, px};

use super::control::{Control, ControlData};
use super::frame::FrameData;
use crate::blocks::motion::Transitions;
use crate::blocks::visual::{Border, Layer, Radius, Shape};
use crate::components::StateStyle;
use crate::msg::Msg;
use crate::theme::ThemeContextExt;

/// Which ground the box sits on (D1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldVariant {
    /// `control_quiet`, the default of text fields.
    #[default]
    Ground,
    /// `surface`, as a Dropdown in field look.
    Surface,
}

impl FieldVariant {
    fn layer(self) -> Layer {
        match self {
            Self::Ground => Layer::Ground,
            Self::Surface => Layer::Surface,
        }
    }
}

/// Data of a field box.
pub struct FieldData {
    /// The control level.
    pub control: ControlData,
    /// Ground or surface.
    pub variant: FieldVariant,
    /// Use the destructive border.
    pub invalid: bool,
    /// Content before the value.
    pub prefix: Option<AnyElement>,
    /// Content after the value.
    pub suffix: Option<AnyElement>,
    /// The component shows a clear button.
    pub clearable: bool,
    /// Name from the surrounding Field label; used when no name is set.
    pub named_by_field: Option<Msg>,
}

impl AsMut<FieldData> for FieldData {
    fn as_mut(&mut self) -> &mut FieldData {
        self
    }
}

impl AsMut<ControlData> for FieldData {
    fn as_mut(&mut self) -> &mut ControlData {
        &mut self.control
    }
}

impl AsMut<FrameData> for FieldData {
    fn as_mut(&mut self) -> &mut FrameData {
        &mut self.control.frame
    }
}

impl FieldData {
    /// A field on `Ground`, owning a keyed focus handle unless the caller
    /// gives one.
    pub fn new(mut control: ControlData) -> Self {
        control.own_focus = true;
        control.frame.transitions = Transitions::field();
        Self {
            control,
            variant: FieldVariant::default(),
            invalid: false,
            prefix: None,
            suffix: None,
            clearable: false,
            named_by_field: None,
        }
    }

    /// The state styles of the box: border (destructive when invalid), hover
    /// border, disabled fill, under the caller's own styles.
    fn box_states(&self, cx: &App) -> StateStyle {
        let theme = cx.theme();
        let (border, hover) = if self.invalid {
            (theme.destructive, theme.destructive)
        } else {
            (theme.border, theme.border_hover)
        };
        StateStyle::new()
            .default(StyleRefinement::default().border_color(border))
            .hover(StyleRefinement::default().border_color(hover))
            .disabled(
                StyleRefinement::default()
                    .bg(theme.surface_hover)
                    .text_color(theme.text_disabled)
                    .border_color(theme.border),
            )
            .overlay(&self.control.states)
    }

    /// Layer, shape, height, padding, invalid border, disabled fill and the
    /// focus border, on the wired root. No children.
    pub fn box_(&mut self, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        if self.control.name.is_none() {
            self.control.name = self.named_by_field.take();
        }
        self.control.frame.layer = self.variant.layer();
        if self.control.frame.shape == Shape::default() {
            self.control.frame.shape = Shape::new(Radius::Md, Border::Hairline);
        }
        self.control.states = self.box_states(cx);
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let base = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_2))
            .min_h(px(self.control.frame.size.height(theme)))
            .px(px(metrics.spacing_3))
            .py(px(metrics.spacing_2));
        let focus = theme.focus_ring;
        self.control
            .wire(base, window, cx)
            .focus(move |s| s.border_color(focus))
    }

    /// [`FieldData::box_`] with `prefix`, `content` and `suffix` inside.
    pub fn wrap(
        &mut self,
        content: impl IntoElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let prefix = self.prefix.take();
        let suffix = self.suffix.take();
        self.box_(window, cx)
            .children(prefix)
            .child(content)
            .children(suffix)
    }
}

/// Builders of the field level. Implemented by `#[derive(Block)]`.
pub trait FieldBox: Control {
    /// Accessor to the field data.
    fn field_mut(&mut self) -> &mut FieldData;

    /// Picks the ground.
    fn variant(mut self, variant: FieldVariant) -> Self {
        self.field_mut().variant = variant;
        self
    }

    /// Marks the value invalid: the border turns destructive.
    fn invalid(mut self, on: bool) -> Self {
        self.field_mut().invalid = on;
        self
    }

    /// Sets the content before the value.
    fn prefix(mut self, el: impl IntoElement) -> Self {
        self.field_mut().prefix = Some(el.into_any_element());
        self
    }

    /// Sets the content after the value.
    fn suffix(mut self, el: impl IntoElement) -> Self {
        self.field_mut().suffix = Some(el.into_any_element());
        self
    }
}
