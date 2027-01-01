//! Demos of the Text and media group (owner: agent 15; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("Label", Group::Text, 15),
        Entry::planned("ClippedText", Group::Text, 15),
        Entry::planned("Icon", Group::Text, 15),
        Entry::planned("Image", Group::Text, 15),
        Entry::planned("Avatar", Group::Text, 15),
    ]
}
