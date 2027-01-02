//! Behavior block `Roving`: one tab stop for a set of items (WAI-ARIA, D4).
//!
//! Responsibility: which item is the tab stop, which item a key moves to, and
//! the keyed focus handles of the items. It draws nothing.
//!
//! shortcut: `typeahead` is only a flag here; matching labels needs the item
//! text, so the menu keeps its own `typeahead` until it adopts this block.

use crate::blocks::{Scope, Slot};
use gpui::{App, ElementId, Entity, FocusHandle, KeyDownEvent, Modifiers, Window};

use super::{Axis, Edge, KeyIntent, Stepper, TextDir};

/// Whether an item takes Tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RovingStop {
    /// A normal tab stop.
    Own,
    /// A `Roving` block decides; ask `Roving::tab_stop`.
    Roving { index: usize },
    /// Never takes focus with Tab.
    Skip,
}

/// Where focus lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RovingMode {
    /// Every item has its own `FocusHandle`.
    Handles,
    /// Focus stays on the container; an active index marks the item.
    ActiveDescendant,
}

/// Describes one roving set. Cheap to build in render.
#[derive(Clone, Debug)]
pub struct Roving {
    pub id: ElementId,
    pub len: usize,
    pub axis: Axis,
    pub mode: RovingMode,
    pub edge: Edge,
    /// Selection follows focus (Radio, Tabs).
    pub follow: bool,
    pub typeahead: bool,
}

/// Keyed state of a set: the active index and, in `Handles` mode, the handles.
pub struct RovingState {
    pub active: Option<usize>,
    handles: Vec<FocusHandle>,
}

impl RovingState {
    /// The focus handle of item `index`, `Handles` mode only.
    pub fn handle(&self, index: usize) -> Option<&FocusHandle> {
        self.handles.get(index)
    }

    /// Moves focus to item `index` and makes it the active one.
    pub fn focus(&mut self, index: usize, window: &mut Window, cx: &mut App) {
        self.active = Some(index);
        if let Some(h) = self.handles.get(index) {
            h.focus(window, cx);
        }
    }
}

impl Roving {
    /// The keyed state of this set, with one handle per item in `Handles` mode.
    /// Call in render only (keyed state panics elsewhere); hand the clone to handlers.
    pub fn state(&self, window: &mut Window, cx: &mut App) -> Entity<RovingState> {
        let state = Scope::new(&self.id).slot(Slot::Roving, window, cx, |_, _| RovingState {
            active: None,
            handles: Vec::new(),
        });
        if self.mode == RovingMode::Handles {
            state.update(cx, |s, cx| {
                s.handles.truncate(self.len);
                while s.handles.len() < self.len {
                    s.handles.push(cx.focus_handle());
                }
            });
        }
        state
    }

    /// Whether item `index` takes Tab: `Own` for the one stop (the chosen item
    /// if enabled, else the first enabled), `Skip` for the rest. In
    /// `ActiveDescendant` mode the container is the stop, so every item skips.
    pub fn tab_stop(&self, index: usize, chosen: Option<usize>, enabled: &[bool]) -> RovingStop {
        if self.mode == RovingMode::ActiveDescendant {
            return RovingStop::Skip;
        }
        if self.stepper(enabled).tab_stop(chosen) == Some(index) {
            RovingStop::Own
        } else {
            RovingStop::Skip
        }
    }

    /// The item a key moves to from `from`, or `None` when the key is not ours.
    /// A result equal to `from` means the key was ours but nothing moved.
    /// (The design sketch had no `from`; the block cannot know it without a window.)
    pub fn on_key(
        &self,
        ev: &KeyDownEvent,
        from: Option<usize>,
        enabled: &[bool],
        dir: TextDir,
    ) -> Option<usize> {
        self.target(&ev.keystroke.key, ev.keystroke.modifiers, from, enabled, dir)
    }

    /// `on_key` on plain key data, for tests and callers without an event.
    pub fn target(
        &self,
        key: &str,
        mods: Modifiers,
        from: Option<usize>,
        enabled: &[bool],
        dir: TextDir,
    ) -> Option<usize> {
        let intent = KeyIntent::from_key(key, mods, self.axis, dir)?;
        match intent {
            KeyIntent::Prev
            | KeyIntent::Next
            | KeyIntent::First
            | KeyIntent::Last
            | KeyIntent::PagePrev
            | KeyIntent::PageNext => self.stepper(enabled).apply(from, intent),
            _ => None,
        }
    }

    fn stepper<'a>(&self, enabled: &'a [bool]) -> Stepper<'a> {
        Stepper { enabled, edge: self.edge, page: 10 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roving(axis: Axis, mode: RovingMode, edge: Edge) -> Roving {
        Roving {
            id: "r".into(),
            len: 4,
            axis,
            mode,
            edge,
            follow: true,
            typeahead: false,
        }
    }

    fn key(r: &Roving, k: &str, from: Option<usize>, enabled: &[bool], dir: TextDir) -> Option<usize> {
        r.target(k, Modifiers::default(), from, enabled, dir)
    }

    #[test]
    fn exactly_one_item_is_the_tab_stop() {
        let r = roving(Axis::Vertical, RovingMode::Handles, Edge::Wrap);
        let en = [false, true, true, true];
        let stops = |chosen| {
            (0..4)
                .map(|i| r.tab_stop(i, chosen, &en) == RovingStop::Own)
                .collect::<Vec<_>>()
        };
        assert_eq!(stops(Some(2)), [false, false, true, false]);
        assert_eq!(stops(None), [false, true, false, false]);
        // A disabled chosen item falls back to the first enabled.
        assert_eq!(stops(Some(0)), [false, true, false, false]);
        assert_eq!(r.tab_stop(0, None, &[false]), RovingStop::Skip);
    }

    #[test]
    fn active_descendant_items_never_take_tab() {
        let r = roving(Axis::Vertical, RovingMode::ActiveDescendant, Edge::Wrap);
        assert_eq!(r.tab_stop(0, Some(0), &[true, true]), RovingStop::Skip);
    }

    #[test]
    fn keys_move_over_enabled_items_by_edge_rule() {
        let en = [true, false, true, true];
        let wrap = roving(Axis::Vertical, RovingMode::Handles, Edge::Wrap);
        let clamp = roving(Axis::Vertical, RovingMode::Handles, Edge::Clamp);
        let l = TextDir::Ltr;
        assert_eq!(key(&wrap, "down", Some(0), &en, l), Some(2));
        assert_eq!(key(&wrap, "down", Some(3), &en, l), Some(0));
        assert_eq!(key(&clamp, "down", Some(3), &en, l), Some(3));
        assert_eq!(key(&clamp, "up", Some(2), &en, l), Some(0));
        assert_eq!(key(&wrap, "home", Some(3), &en, l), Some(0));
        assert_eq!(key(&wrap, "end", Some(0), &en, l), Some(3));
        assert_eq!(key(&wrap, "down", None, &en, l), Some(0));
    }

    #[test]
    fn foreign_keys_and_wrong_axis_are_not_ours() {
        let r = roving(Axis::Horizontal, RovingMode::Handles, Edge::Wrap);
        let en = [true; 4];
        assert_eq!(key(&r, "down", Some(0), &en, TextDir::Ltr), None);
        assert_eq!(key(&r, "a", Some(0), &en, TextDir::Ltr), None);
        assert_eq!(key(&r, "enter", Some(0), &en, TextDir::Ltr), None);
        assert_eq!(key(&r, "right", Some(0), &[false; 4], TextDir::Ltr), None);
    }

    #[test]
    fn rtl_flips_horizontal_arrows() {
        let r = roving(Axis::Horizontal, RovingMode::Handles, Edge::Clamp);
        let en = [true; 4];
        assert_eq!(key(&r, "right", Some(2), &en, TextDir::Ltr), Some(3));
        assert_eq!(key(&r, "right", Some(2), &en, TextDir::Rtl), Some(1));
        assert_eq!(key(&r, "left", Some(2), &en, TextDir::Rtl), Some(3));
    }
}
