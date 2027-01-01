//! U2: blocks and levels (see `docs/plans/blocks-and-motion-design.md`).
//!
//! Frozen in phase 0 until phase 7. Every group module glob re-exports its
//! files, so adding a type to a stub file never needs an edit here.

pub mod behavior;
pub mod levels;
pub mod motion;
mod state;
pub mod visual;

#[allow(unused_imports)]
pub use behavior::*;
#[allow(unused_imports)]
pub use levels::*;
#[allow(unused_imports)]
pub use motion::*;
#[allow(unused_imports)]
pub use state::*;
#[allow(unused_imports)]
pub use visual::*;

/// Traits and types a component imports to use the levels (design 3.4).
pub mod prelude {
    #[allow(unused_imports)]
    pub use super::behavior::*;
    #[allow(unused_imports)]
    pub use super::levels::*;
    #[allow(unused_imports)]
    pub use super::motion::*;
    #[allow(unused_imports)]
    pub use super::state::*;
    #[allow(unused_imports)]
    pub use super::visual::*;
}
