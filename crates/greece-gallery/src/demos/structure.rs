//! Demos of the Structure group (owner: agent 14; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("Card", Group::Structure, 14),
        Entry::planned("Panel", Group::Structure, 14),
        Entry::planned("Separator", Group::Structure, 14),
        Entry::planned("Tabs", Group::Structure, 14),
        Entry::planned("PageDots", Group::Structure, 14),
        Entry::planned("InfoCard", Group::Structure, 14),
        Entry::planned("NavBar", Group::Structure, 14),
        Entry::planned("Container", Group::Structure, 14),
    ]
}
