//! Level `pressable`: click, Enter/Space, tooltip and expanded (design 2.6).

use std::rc::Rc;

use gpui::{AnyElement, App, ClickEvent, Div, IntoElement, Stateful, Window, prelude::*};

use super::control::{Control, ControlData};
use super::frame::FrameData;
use crate::blocks::motion::Transitions;
use crate::components::Tooltip;
use crate::msg::Msg;

/// `Fn(A, &mut Window, &mut App)`, the handler alias components redeclared.
pub type Callback<A> = Rc<dyn Fn(A, &mut Window, &mut App)>;

/// Click handler of a pressable.
pub type ClickCallback = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Data every Pressable carries.
#[derive(Clone)]
pub struct PressData {
    /// The control level.
    pub control: ControlData,
    /// Click handler. Taken by [`PressData::root`].
    pub on_click: Option<ClickCallback>,
    /// Tooltip text. Also the accessible name of an icon-only control.
    pub tooltip: Option<Msg>,
    /// `aria_expanded` for triggers.
    pub expanded: Option<bool>,
}

impl AsMut<PressData> for PressData {
    fn as_mut(&mut self) -> &mut PressData {
        self
    }
}

impl AsMut<ControlData> for PressData {
    fn as_mut(&mut self) -> &mut ControlData {
        &mut self.control
    }
}

impl AsMut<FrameData> for PressData {
    fn as_mut(&mut self) -> &mut FrameData {
        &mut self.control.frame
    }
}

impl PressData {
    /// A pressable on the given control data.
    pub fn new(mut control: ControlData) -> Self {
        control.frame.transitions = Transitions::pressable();
        Self {
            control,
            on_click: None,
            tooltip: None,
            expanded: None,
        }
    }

    /// `ControlData::wire`, then click (blocked when disabled), `aria_expanded`
    /// and the tooltip wrapper. Returns the element; the caller adds children
    /// before with `base`.
    ///
    /// shortcut: press animates the fill only, no press-scale yet (gpui has no
    /// element transform; `PressScale` resizes), and no inert-without-handler
    /// rule (Card). Add both when a component needs them.
    pub fn root(&mut self, base: Div, window: &mut Window, cx: &mut App) -> AnyElement {
        self.root_with(base, window, cx, |element, _| element)
    }

    /// Like [`PressData::root`], with a hook that decorates the wired element
    /// (state attributes, tint, children) before click, expanded and the
    /// tooltip wrapper are applied.
    pub fn root_with(
        &mut self,
        base: Div,
        window: &mut Window,
        cx: &mut App,
        decorate: impl FnOnce(Stateful<Div>, &App) -> Stateful<Div>,
    ) -> AnyElement {
        if self.control.name.is_none() {
            self.control.name = self.tooltip.clone();
        }
        let wired = self.control.wire(base, window, cx);
        let mut element = decorate(wired, cx);
        if let Some(open) = self.expanded {
            element = element.aria_expanded(open);
        }
        if !self.control.disabled
            && let Some(on_click) = self.on_click.take()
        {
            element = element.on_click(move |event, window, cx| on_click(event, window, cx));
        }
        match self.tooltip.as_ref().map(Msg::resolve) {
            Some(text) => Tooltip::with_id(self.control.child_id("tip"), text)
                .child(element)
                .into_any_element(),
            None => element.into_any_element(),
        }
    }
}

/// Builders of the pressable level. Implemented by `#[derive(Block)]`.
pub trait Pressable: Control {
    /// Accessor to the press data.
    fn press_mut(&mut self) -> &mut PressData;

    /// Sets the click handler.
    fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.press_mut().on_click = Some(Rc::new(f));
        self
    }

    /// Sets the tooltip.
    fn tooltip(mut self, tip: impl Into<Msg>) -> Self {
        self.press_mut().tooltip = Some(tip.into());
        self
    }

    /// Sets `aria_expanded`.
    fn expanded(mut self, open: bool) -> Self {
        self.press_mut().expanded = Some(open);
        self
    }
}
