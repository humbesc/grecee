//! Demos of the Slider group (owner: agent 10; 0 means the shell kit stream).
//!
//! Step 0 placeholder: one `Planned` entry per component. The owner replaces
//! each placeholder with a demo that meets section 14.8 of the design plan and
//! sets the status to `Done`.

use crate::catalog::{Entry, Group};

/// The catalogue entries of this group.
pub fn entries() -> Vec<Entry> {
    vec![
        Entry::planned("Slider", Group::Slider, 10),
        Entry::planned("RangeSlider", Group::Slider, 10),
    ]
}
