//! Demos of the Shells group (owner: agent 0; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("Fullscreen", Group::Shells, 0),
        Entry::planned("Centered", Group::Shells, 0),
        Entry::planned("Sidebar", Group::Shells, 0),
        Entry::planned("Split", Group::Shells, 0),
        Entry::planned("Workspace", Group::Shells, 0),
        Entry::planned("Custom compose", Group::Shells, 0),
    ]
}
