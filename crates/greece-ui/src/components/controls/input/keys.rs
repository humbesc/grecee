//! Maps a keystroke to a text-editing action.
//!
//! Responsibility: the default key bindings of text entry, as a pure function.
//! On macOS `cmd` is the shortcut key, `cmd-left/right` go to line edges and
//! `alt` moves by word. Elsewhere `ctrl` is the shortcut key and moves by word.

use gpui::Keystroke;

use super::edit::{Command, Motion};

/// What a keystroke asks for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum KeyAction {
    /// An edit with no clipboard.
    Edit(Command),
    Copy,
    Cut,
    Paste,
    /// Enter in a single-line input, or the primary modifier with Enter.
    Submit,
}

/// The action for `keystroke`, or `None` when the key is not text entry's.
///
/// Tab and Escape are never taken, so focus movement and dismissal still work.
pub(crate) fn action_for(keystroke: &Keystroke, multiline: bool) -> Option<KeyAction> {
    let m = keystroke.modifiers;
    let shortcut = m.control || m.platform;
    let word = m.control || m.alt;
    let extend = m.shift;
    let motion = |motion| Some(KeyAction::Edit(Command::Move(motion, extend)));
    match keystroke.key.as_str() {
        "a" if shortcut => Some(KeyAction::Edit(Command::SelectAll)),
        "c" if shortcut => Some(KeyAction::Copy),
        "x" if shortcut => Some(KeyAction::Cut),
        "v" if shortcut => Some(KeyAction::Paste),
        "left" if m.platform => motion(Motion::LineStart),
        "right" if m.platform => motion(Motion::LineEnd),
        "left" if word => motion(Motion::WordLeft),
        "right" if word => motion(Motion::WordRight),
        "left" => motion(Motion::Left),
        "right" => motion(Motion::Right),
        "home" if m.control => motion(Motion::DocStart),
        "end" if m.control => motion(Motion::DocEnd),
        "home" => motion(Motion::LineStart),
        "end" => motion(Motion::LineEnd),
        "up" if multiline => motion(Motion::Up),
        "down" if multiline => motion(Motion::Down),
        "backspace" if word => Some(KeyAction::Edit(Command::DeleteWordBack)),
        "backspace" => Some(KeyAction::Edit(Command::Backspace)),
        "delete" if word => Some(KeyAction::Edit(Command::DeleteWordForward)),
        "delete" => Some(KeyAction::Edit(Command::Delete)),
        "enter" if !multiline || shortcut => Some(KeyAction::Submit),
        "enter" => Some(KeyAction::Edit(Command::Insert("\n".into()))),
        "tab" | "escape" => None,
        _ if shortcut || m.alt => None,
        _ => keystroke
            .key_char
            .as_ref()
            .filter(|text| !text.is_empty())
            .map(|text| KeyAction::Edit(Command::Insert(text.clone()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Modifiers;

    fn stroke(key: &str, modifiers: Modifiers, key_char: Option<&str>) -> Keystroke {
        Keystroke {
            modifiers,
            key: key.into(),
            key_char: key_char.map(Into::into),
        }
    }

    fn ctrl() -> Modifiers {
        Modifiers {
            control: true,
            ..Default::default()
        }
    }

    #[test]
    fn typing_inserts_and_shortcuts_do_not() {
        let plain = Modifiers::default();
        assert_eq!(
            action_for(&stroke("a", plain, Some("a")), false),
            Some(KeyAction::Edit(Command::Insert("a".into())))
        );
        assert_eq!(
            action_for(&stroke("a", ctrl(), None), false),
            Some(KeyAction::Edit(Command::SelectAll))
        );
        assert_eq!(action_for(&stroke("q", ctrl(), None), false), None);
        assert_eq!(action_for(&stroke("tab", plain, None), false), None);
        assert_eq!(action_for(&stroke("escape", plain, None), false), None);
    }

    #[test]
    fn enter_depends_on_lines() {
        let plain = Modifiers::default();
        let enter = |m, multi| action_for(&stroke("enter", m, None), multi);
        assert_eq!(enter(plain, false), Some(KeyAction::Submit));
        assert_eq!(
            enter(plain, true),
            Some(KeyAction::Edit(Command::Insert("\n".into())))
        );
        assert_eq!(enter(ctrl(), true), Some(KeyAction::Submit));
    }

    #[test]
    fn movement_and_clipboard() {
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        assert_eq!(
            action_for(&stroke("left", shift, None), false),
            Some(KeyAction::Edit(Command::Move(Motion::Left, true)))
        );
        assert_eq!(
            action_for(&stroke("right", ctrl(), None), false),
            Some(KeyAction::Edit(Command::Move(Motion::WordRight, false)))
        );
        assert_eq!(
            action_for(&stroke("up", Modifiers::default(), None), false),
            None
        );
        assert_eq!(
            action_for(&stroke("v", ctrl(), None), false),
            Some(KeyAction::Paste)
        );
    }
}
