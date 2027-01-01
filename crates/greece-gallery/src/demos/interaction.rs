//! Demos of the Interaction group (owner: agent 18; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("DragAndDrop", Group::Interaction, 18),
        Entry::planned("LongPress", Group::Interaction, 18),
        Entry::planned("Swipe", Group::Interaction, 18),
    ]
}
