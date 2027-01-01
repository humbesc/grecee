//! Demos of the Lists group (owner: agent 5; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("VirtualList", Group::Lists, 5),
        Entry::planned("Lazy", Group::Lists, 5),
        Entry::planned("ScrollAnchor", Group::Lists, 5),
        Entry::planned("EdgeFade", Group::Lists, 5),
        Entry::planned("Carousel", Group::Lists, 5),
    ]
}
