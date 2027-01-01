//! Demos of the Buttons group (owner: agent 7; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("Button", Group::Buttons, 7),
        Entry::planned("IconButton", Group::Buttons, 7),
        Entry::planned("SplitButton", Group::Buttons, 7),
        Entry::planned("Kbd", Group::Buttons, 7),
    ]
}
