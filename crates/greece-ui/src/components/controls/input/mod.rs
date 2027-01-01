//! Text editing internals: selection, caret movement and key mapping.
//!
//! Responsibility: turn keystrokes into edits of a plain string, with no
//! drawing and no GPUI state. [`edit`] holds the pure text model,
//! [`keys`] maps a keystroke to a command. `TextInput` and `OtpInput` call
//! these and own the drawing and the clipboard.

pub(crate) mod edit;
pub(crate) mod keys;

use gpui::{App, ClipboardItem, ClipboardKind};

/// The text on the standard clipboard, if any.
pub(crate) fn clipboard_text(cx: &App) -> Option<String> {
    cx.read_clipboard(ClipboardKind::Standard)
        .and_then(|item| item.text())
}

/// Puts `text` on the standard clipboard.
pub(crate) fn set_clipboard_text(cx: &App, text: String) {
    cx.write_clipboard(ClipboardKind::Standard, ClipboardItem::new_string(text));
}
