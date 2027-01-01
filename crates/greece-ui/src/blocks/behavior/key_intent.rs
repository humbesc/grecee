//! Behavior block `KeyIntent`: one table from a key name to what the user means.
//!
//! Responsibility: pure key mapping. No window, no state. `TextDir` swaps Left
//! and Right in right-to-left text; Up and Down never swap.

use gpui::Modifiers;

/// What a key asks a list-like component to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyIntent {
    Prev,
    Next,
    First,
    Last,
    PagePrev,
    PageNext,
    Activate,
    Dismiss,
    ContextMenu,
}

/// The arrow keys a component answers to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    #[default]
    Vertical,
    /// All four arrows.
    Both,
}

/// The direction of the text. Left and Right swap in `Rtl`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextDir {
    #[default]
    Ltr,
    Rtl,
}

impl TextDir {
    /// The direction of the first locale in the active locale chain.
    pub fn locale() -> Self {
        use unic_langid::CharacterDirection;
        match crate::i18n::locale_chain().first() {
            Some(l) if l.character_direction() == CharacterDirection::RTL => Self::Rtl,
            _ => Self::Ltr,
        }
    }
}

impl KeyIntent {
    /// `key` is gpui's lowercase `keystroke.key` ("down", "home", "pageup", ...).
    /// Ctrl, Alt and the platform key turn every key but `ContextMenu` off.
    /// Shift is ignored here, so callers can read it to extend a selection.
    pub fn from_key(key: &str, mods: Modifiers, axis: Axis, dir: TextDir) -> Option<Self> {
        if key == "menu" || (key == "f10" && mods.shift) {
            return Some(Self::ContextMenu);
        }
        if mods.control || mods.alt || mods.platform {
            return None;
        }
        let vertical = matches!(axis, Axis::Vertical | Axis::Both);
        let horizontal = matches!(axis, Axis::Horizontal | Axis::Both);
        let rtl = dir == TextDir::Rtl;
        match key {
            "up" if vertical => Some(Self::Prev),
            "down" if vertical => Some(Self::Next),
            "left" if horizontal => Some(if rtl { Self::Next } else { Self::Prev }),
            "right" if horizontal => Some(if rtl { Self::Prev } else { Self::Next }),
            "home" => Some(Self::First),
            "end" => Some(Self::Last),
            "pageup" => Some(Self::PagePrev),
            "pagedown" => Some(Self::PageNext),
            "enter" | "space" => Some(Self::Activate),
            "escape" => Some(Self::Dismiss),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: &str, axis: Axis, dir: TextDir) -> Option<KeyIntent> {
        KeyIntent::from_key(k, Modifiers::default(), axis, dir)
    }

    #[test]
    fn axis_picks_the_arrows() {
        use KeyIntent::*;
        let l = TextDir::Ltr;
        assert_eq!(key("down", Axis::Vertical, l), Some(Next));
        assert_eq!(key("up", Axis::Vertical, l), Some(Prev));
        assert_eq!(key("left", Axis::Vertical, l), None);
        assert_eq!(key("right", Axis::Horizontal, l), Some(Next));
        assert_eq!(key("left", Axis::Horizontal, l), Some(Prev));
        assert_eq!(key("down", Axis::Horizontal, l), None);
        for (k, want) in [("down", Next), ("right", Next), ("up", Prev), ("left", Prev)] {
            assert_eq!(key(k, Axis::Both, l), Some(want));
        }
    }

    #[test]
    fn rtl_swaps_left_and_right_only() {
        use KeyIntent::*;
        let r = TextDir::Rtl;
        assert_eq!(key("left", Axis::Horizontal, r), Some(Next));
        assert_eq!(key("right", Axis::Horizontal, r), Some(Prev));
        assert_eq!(key("down", Axis::Both, r), Some(Next));
        assert_eq!(key("up", Axis::Both, r), Some(Prev));
    }

    #[test]
    fn fixed_keys_ignore_axis_and_direction() {
        use KeyIntent::*;
        for dir in [TextDir::Ltr, TextDir::Rtl] {
            for (k, want) in [
                ("home", First),
                ("end", Last),
                ("pageup", PagePrev),
                ("pagedown", PageNext),
                ("enter", Activate),
                ("space", Activate),
                ("escape", Dismiss),
                ("menu", ContextMenu),
            ] {
                assert_eq!(key(k, Axis::Horizontal, dir), Some(want));
            }
        }
        assert_eq!(key("a", Axis::Both, TextDir::Ltr), None);
    }

    #[test]
    fn modifiers_turn_keys_off_but_shift_f10_opens_the_menu() {
        let ctrl = Modifiers { control: true, ..Modifiers::default() };
        let shift = Modifiers { shift: true, ..Modifiers::default() };
        let (v, l) = (Axis::Vertical, TextDir::Ltr);
        assert_eq!(KeyIntent::from_key("down", ctrl, v, l), None);
        assert_eq!(KeyIntent::from_key("down", shift, v, l), Some(KeyIntent::Next));
        assert_eq!(KeyIntent::from_key("f10", shift, v, l), Some(KeyIntent::ContextMenu));
        assert_eq!(KeyIntent::from_key("f10", Modifiers::default(), v, l), None);
    }
}
