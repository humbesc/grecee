//! Responsive width classification.
//!
//! A [`Room`] is a named width class computed from the content area, not the
//! raw viewport. [`AppWidth`] uses the same six-step ladder for the full
//! application viewport. Shell chrome such as side panels and nav bars follows
//! `AppWidth`, while screen content follows `Room`. This keeps a panel resize
//! from changing the width class that controls the panel itself.
//!
//! Responsibility: classify a width into a six-step ladder.
//!
//! ```
//! use greece_ui::layout::{Breakpoints, Room};
//!
//! let room = Room::from_width(800.0, &Breakpoints::default());
//! assert_eq!(room, Room::Wide);
//! assert!(room.at_least(Room::Regular) && !room.is_compact());
//! ```

mod breakpoints;
mod ladder;
mod steady;

pub use breakpoints::Breakpoints;
pub use steady::Steady;

use ladder::width_ladder;

width_ladder!(
    /// Width class for the current content area.
    Room
);

width_ladder!(
    /// Width class for the full application viewport.
    ///
    /// Unlike [`Room`], this value does not change when shell panels consume
    /// content space. Shell layout decisions for Left/Right regions use
    /// `AppWidth`; screen content uses `Room`.
    AppWidth
);

#[cfg(test)]
mod tests;
