//! Demos of the Feedback group (owner: agent 13; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("Toast", Group::Feedback, 13),
        Entry::planned("Notice", Group::Feedback, 13),
        Entry::planned("Badge", Group::Feedback, 13),
        Entry::planned("Skeleton", Group::Feedback, 13),
        Entry::planned("Spinner", Group::Feedback, 13),
        Entry::planned("EmptyState", Group::Feedback, 13),
        Entry::planned("Hint", Group::Feedback, 13),
    ]
}
