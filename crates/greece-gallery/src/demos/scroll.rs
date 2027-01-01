//! Demos of the Scroll group (owner: agent 4; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("ScrollArea", Group::Scroll, 4),
        Entry::planned("Scrollbar", Group::Scroll, 4),
        Entry::planned("SmoothScroll", Group::Scroll, 4),
        Entry::planned("WheelNotch", Group::Scroll, 4),
        Entry::planned("ScrollToTop", Group::Scroll, 4),
    ]
}
