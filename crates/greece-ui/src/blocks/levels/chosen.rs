//! Level `chosen`: a required on / off / mixed state (design 2.6, D3).
//!
//! One [`Tri`] state; the role decides whether it reads as `aria_toggled` or
//! `aria_selected`. Things that are only sometimes chosen (Tab, Table row)
//! embed [`ChosenMark`] instead and stay `Pressable` or `Row`.

use gpui::prelude::*;
use gpui::{AnyElement, App, Div, Role, Stateful, StatefulInteractiveElement, Toggled, Window};

use super::control::ControlData;
use super::frame::FrameData;
use super::pressable::{Callback, PressData, Pressable};
use crate::components::Tooltip;
use crate::msg::Msg;

/// The one chosen state (D3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tri {
    /// Not chosen.
    #[default]
    Off,
    /// Chosen.
    On,
    /// Partly chosen.
    Mixed,
}

impl Tri {
    /// The state a click moves to. A partly-on control turns fully on, as
    /// native checkboxes do.
    pub fn next(self) -> Self {
        if self == Self::On { Self::Off } else { Self::On }
    }
}

impl From<bool> for Tri {
    fn from(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}

impl From<Tri> for Toggled {
    fn from(state: Tri) -> Self {
        match state {
            Tri::Off => Toggled::False,
            Tri::On => Toggled::True,
            Tri::Mixed => Toggled::Mixed,
        }
    }
}

/// Which accessibility attribute carries the state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Semantics {
    /// `aria_toggled`.
    #[default]
    Toggle,
    /// `aria_selected`.
    Select,
}

impl Semantics {
    /// The attribute a role uses. Check boxes, switches and radios toggle;
    /// everything else selects.
    pub fn of(role: Role) -> Self {
        match role {
            Role::CheckBox | Role::Switch | Role::RadioButton | Role::MenuItemCheckBox => {
                Self::Toggle
            }
            _ => Self::Select,
        }
    }
}

/// The value block: a [`Tri`] and the attribute that reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChosenMark {
    /// The state.
    pub state: Tri,
    /// How it is reported.
    pub semantics: Semantics,
}

impl ChosenMark {
    /// A mark whose attribute follows `role`.
    pub fn for_role(state: Tri, role: Role) -> Self {
        Self { state, semantics: Semantics::of(role) }
    }

    /// Sets the one attribute on `el`. `Select` reports only `On` as selected.
    pub fn wire<E: StatefulInteractiveElement>(&self, el: E) -> E {
        match self.semantics {
            Semantics::Toggle => el.aria_toggled(self.state.into()),
            Semantics::Select => el.aria_selected(self.state == Tri::On),
        }
    }
}

/// Click, expanded and tooltip on an already wired element. Shared with `Row`.
pub(super) fn press_tail(press: &mut PressData, mut element: Stateful<Div>) -> AnyElement {
    if let Some(open) = press.expanded {
        element = element.aria_expanded(open);
    }
    if !press.control.disabled
        && let Some(on_click) = press.on_click.take()
    {
        element = element.on_click(move |event, window, cx| on_click(event, window, cx));
    }
    match press.tooltip.as_ref().map(Msg::resolve) {
        Some(text) => Tooltip::with_id(press.control.child_id("tip"), text)
            .child(element)
            .into_any_element(),
        None => element.into_any_element(),
    }
}

/// Data of a required-state control.
pub struct ChosenData {
    /// The pressable level.
    pub press: PressData,
    /// The state and its attribute.
    pub mark: ChosenMark,
    /// `(index, of)`, 1-based, for `aria_position_in_set`.
    pub position: Option<(usize, usize)>,
    /// Called with the next state on click. Not called when disabled.
    pub on_change: Option<Callback<Tri>>,
}

impl AsMut<ChosenData> for ChosenData {
    fn as_mut(&mut self) -> &mut ChosenData {
        self
    }
}

impl AsMut<PressData> for ChosenData {
    fn as_mut(&mut self) -> &mut PressData {
        &mut self.press
    }
}

impl AsMut<ControlData> for ChosenData {
    fn as_mut(&mut self) -> &mut ControlData {
        &mut self.press.control
    }
}

impl AsMut<FrameData> for ChosenData {
    fn as_mut(&mut self) -> &mut FrameData {
        &mut self.press.control.frame
    }
}

impl ChosenData {
    /// A chosen control, off, its attribute picked from the control's role.
    pub fn new(control: ControlData) -> Self {
        let mark = ChosenMark::for_role(Tri::Off, control.role);
        Self { press: PressData::new(control), mark, position: None, on_change: None }
    }

    /// The wired root: `ControlData::wire`, the state attribute, position in
    /// set, click and tooltip. The caller adds the mark and label to `base`.
    ///
    /// shortcut: repeats the tail of `PressData::root` (`press_tail`) because
    /// the attribute must land before the tooltip wrapper; fold into it with a
    /// decorate hook when `pressable.rs` is free.
    pub fn root(&mut self, base: Div, window: &mut Window, cx: &mut App) -> AnyElement {
        let control = &mut self.press.control;
        if control.name.is_none() {
            control.name = self.press.tooltip.clone();
        }
        debug_assert!(control.name.is_some(), "chosen control `{}` has no spoken name", control.id);
        let mut element = self.mark.wire(control.wire(base, window, cx));
        if let Some((index, of)) = self.position {
            element = element.aria_position_in_set(index).aria_size_of_set(of);
        }
        if let Some(on_change) = self.on_change.take() {
            let next = self.mark.state.next();
            let before = self.press.on_click.take();
            self.press.on_click = Some(std::rc::Rc::new(move |event, window, cx| {
                if let Some(before) = &before {
                    before(event, window, cx);
                }
                on_change(next, window, cx);
            }));
        }
        press_tail(&mut self.press, element)
    }
}

/// Builders of the chosen level. Implemented by `#[derive(Block)]`.
pub trait Chosen: Pressable {
    /// Accessor to the chosen data.
    fn chosen_mut(&mut self) -> &mut ChosenData;

    /// Sets on or off.
    fn chosen(mut self, on: bool) -> Self {
        self.chosen_mut().mark.state = on.into();
        self
    }

    /// Sets the partly-on state.
    fn mixed(mut self) -> Self {
        self.chosen_mut().mark.state = Tri::Mixed;
        self
    }

    /// Sets the position in a set of `of` (1-based `index`).
    fn position(mut self, index: usize, of: usize) -> Self {
        self.chosen_mut().position = Some((index, of));
        self
    }

    /// Sets the handler called with the next state on click.
    fn on_change(mut self, f: impl Fn(Tri, &mut Window, &mut App) + 'static) -> Self {
        self.chosen_mut().on_change = Some(std::rc::Rc::new(f));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_moves_mixed_to_on_and_on_to_off() {
        assert_eq!(Tri::Off.next(), Tri::On);
        assert_eq!(Tri::Mixed.next(), Tri::On);
        assert_eq!(Tri::On.next(), Tri::Off);
    }

    #[test]
    fn role_picks_the_attribute() {
        assert_eq!(Semantics::of(Role::Switch), Semantics::Toggle);
        assert_eq!(Semantics::of(Role::RadioButton), Semantics::Toggle);
        assert_eq!(Semantics::of(Role::Tab), Semantics::Select);
    }
}
