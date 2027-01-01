//! Text editing internals: selection, caret movement and key mapping.
//!
//! Responsibility: turn keystrokes into edits of a plain string, with no
//! drawing and no GPUI state. [`edit`] holds the pure text model,
//! [`keys`] maps a keystroke to a command. `TextInput` and `OtpInput` call
//! these and own the drawing and the clipboard.

pub(crate) mod edit;
pub(crate) mod keys;
