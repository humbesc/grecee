//! Demos of the Text entry group (owner: agent 9; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("TextInput", Group::TextEntry, 9),
        Entry::planned("OtpInput", Group::TextEntry, 9),
        Entry::planned("Form", Group::TextEntry, 9),
        Entry::planned("Field", Group::TextEntry, 9),
    ]
}
