//! Demos of the Layout group (owner: agent 2; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("Room", Group::Layout, 2),
        Entry::planned("AppWidth", Group::Layout, 2),
        Entry::planned("Breakpoints", Group::Layout, 2),
        Entry::planned("Steady", Group::Layout, 2),
    ]
}
