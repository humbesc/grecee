//! Demos of the Overlays group (owner: agent 11; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("Popover", Group::Overlays, 11),
        Entry::planned("Popup", Group::Overlays, 11),
        Entry::planned("Menu", Group::Overlays, 11),
        Entry::planned("Tooltip", Group::Overlays, 11),
    ]
}
