//! Key handling for a menu.
//!
//! Responsibility: turn one key press into a change of the active row, a pick
//! or a close.

use std::rc::Rc;
use std::time::Instant;

use gpui::{App, Entity, KeyDownEvent, Window};

use super::nav::typeahead;
use super::{Callback, MenuState, Slot, pick};
use crate::blocks::behavior::{Axis, KeyIntent, Roving, TextDir};

/// Everything the key handler needs; cloned into the `on_key_down` closure.
pub(super) struct KeyCtx {
    pub(super) state: Entity<MenuState>,
    pub(super) slots: Rc<Vec<Slot>>,
    pub(super) pickable: Vec<bool>,
    pub(super) roving: Roving,
    pub(super) close: Option<Callback>,
    pub(super) back: Option<Callback>,
}

impl KeyCtx {
    /// Handles one key press and stops it when the menu used it.
    pub(super) fn handle(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let handled =
            self.named_key(event, window, cx) || self.typed_text(event, cx);
        if handled {
            cx.stop_propagation();
            window.refresh();
        }
    }

    fn move_to(&self, to: Option<usize>, cx: &mut App) {
        if to.is_some() {
            self.state.update(cx, |s, cx| {
                s.active = to;
                s.open_sub = None;
                cx.notify();
            });
        }
    }

    fn pick(&self, ix: usize, window: &mut Window, cx: &mut App) {
        pick(&self.state, &self.slots, ix, &self.close, window, cx);
    }

    /// Arrows, Home, End, Enter, Space, Escape. False when `key` is none of them.
    fn named_key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        let key = event.keystroke.key.as_str();
        let (active, open_sub) = {
            let s = self.state.read(cx);
            (s.active, s.open_sub)
        };
        let dir = TextDir::locale();
        // Right opens a submenu and Left goes back; the locale direction swaps them.
        let side = KeyIntent::from_key(key, event.keystroke.modifiers, Axis::Horizontal, dir);
        match key {
            "down" | "up" | "home" | "end" => {
                let to = self.roving.on_key(event, active, &self.pickable, dir);
                self.move_to(to, cx);
            }
            "left" | "right" if side == Some(KeyIntent::Next) => {
                if let Some(ix) = active.filter(|&i| self.slots[i].has_submenu) {
                    self.pick(ix, window, cx);
                }
            }
            "escape" | "left" | "right"
                if open_sub.is_some() && (key == "escape" || side.is_some()) =>
            {
                self.state.update(cx, |s, cx| {
                    s.open_sub = None;
                    cx.notify();
                });
            }
            "left" | "right" if side == Some(KeyIntent::Prev) => {
                if let Some(back) = &self.back {
                    back(window, cx);
                }
            }
            "escape" => {
                if let Some(exit) = self.back.as_ref().or(self.close.as_ref()) {
                    exit(window, cx);
                }
            }
            "enter" | "space" => {
                if let Some(ix) = active {
                    self.pick(ix, window, cx);
                }
            }
            _ => return false,
        }
        true
    }

    /// Type-to-search. False when the key is not plain text.
    fn typed_text(&self, event: &KeyDownEvent, cx: &mut App) -> bool {
        let m = event.keystroke.modifiers;
        let typed = event
            .keystroke
            .key_char
            .as_deref()
            .filter(|_| !m.control && !m.alt && !m.platform);
        let Some(text) = typed.filter(|t| t.chars().all(|c| !c.is_control())) else {
            return false;
        };
        let rows: Vec<(bool, &str)> = self
            .slots
            .iter()
            .map(|s| (s.pickable, s.label.as_ref()))
            .collect();
        let hit = self.state.update(cx, |s, _| {
            let word = s.typed.push(text, Instant::now()).to_owned();
            typeahead(&rows, s.active, &word)
        });
        self.move_to(hit, cx);
        true
    }
}
