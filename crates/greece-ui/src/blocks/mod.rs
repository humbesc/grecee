//! U2: blocks and levels (see `docs/plans/blocks-and-motion-design.md`).
//!
//! Frozen in phase 0 until phase 7. Every group module glob re-exports its
//! files, so adding a type to a stub file never needs an edit here.

pub mod behavior;
pub mod levels;
pub mod motion;
mod state;
pub mod visual;

pub use behavior::*;
pub use levels::*;
pub use motion::*;
pub use state::*;
pub use visual::*;

/// Traits and types a component imports to use the levels (design 3.4).
pub mod prelude {
    pub use super::behavior::*;
    pub use super::levels::*;
    pub use super::motion::*;
    pub use super::state::*;
    pub use super::visual::*;
}
