//! Demos of the Toggles group (owner: agent 8; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("Checkbox", Group::Toggles, 8),
        Entry::planned("Switch", Group::Toggles, 8),
        Entry::planned("Radio", Group::Toggles, 8),
        Entry::planned("RadioGroup", Group::Toggles, 8),
    ]
}
