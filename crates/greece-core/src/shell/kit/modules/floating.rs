//! The floating module: the slot above everything else.

use crate::shell::Region;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div};

use super::Sides;
use crate::shell::kit::frame::Frame;

/// The Floating region, drawn over the whole shell.
///
/// Its panel is the Floating panel of [`Sides`] (a shell default or a screen
/// override), so a shell with this module should also have `Sides`.
#[derive(Default)]
pub struct Floating;

impl Floating {
    /// A floating slot.
    pub fn new() -> Self {
        Self
    }

    /// Draws the Floating panel of `sides` when it is shown and open.
    pub fn render_from(&self, sides: &Sides, frame: &Frame) -> Option<AnyElement> {
        let panel = sides.panel(Region::Floating)?;
        if sides
            .behavior_map()
            .get(Region::Floating, frame.room)
            .is_hidden()
            || !panel.is_open()
        {
            return None;
        }
        Some(
            div()
                .absolute()
                .inset_0()
                .child(panel.view().clone())
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_floating_draws_nothing() {
        assert!(
            Floating::new()
                .render_from(&Sides::adaptive(), &fake())
                .is_none()
        );
    }

    fn fake() -> Frame<'static> {
        use crate::room::{Breakpoints, Room};
        use crate::shell::kit::modules::Resize;
        use crate::shell::kit::{Env, NavFacts, Updater};
        use gpui::{Size, px};
        let resize: &'static Resize = Box::leak(Box::new(Resize::new()));
        let updater: &'static Updater = Box::leak(Box::new(Updater::detached()));
        let env = Env::new(
            Size::new(px(800.0), px(600.0)),
            Breakpoints::default(),
            Room::Wide,
        );
        Frame::new(env, resize, NavFacts::INACTIVE, updater)
    }
}
