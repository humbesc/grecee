//! Demos of the Motion group (owner: agent 3; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("Easing", Group::Motion, 3),
        Entry::planned("HoverFade", Group::Motion, 3),
        Entry::planned("Presence", Group::Motion, 3),
        Entry::planned("PressScale", Group::Motion, 3),
        Entry::planned("Flight", Group::Motion, 3),
        Entry::planned("Cascade", Group::Motion, 3),
        Entry::planned("Springs", Group::Motion, 3),
    ]
}
