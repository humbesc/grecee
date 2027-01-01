//! The shell authoring kit.
//!
//! Three layers:
//!
//! 1. [`ShellHost`] implements `Render` and the whole `Shell` contract once.
//! 2. [`modules`] are opt-in parts (content, title bar, sides, nav, footing,
//!    floating) that implement only the capability traits they support.
//! 3. [`ShellSpec`] picks the modules and, optionally, how they are arranged.

mod capability;
mod compat;
mod frame;
mod host;
pub mod modules;
mod parts;
pub mod presets;
mod spec;
#[cfg(test)]
mod tests;
mod updater;
mod width;

pub use capability::{Animated, Measured, Rendered, ScreenAware, ScreenParts};
pub use frame::{Env, Frame, NavFacts};
pub use host::{ShellHost, ShellLayout};
pub use parts::{Parts, ShellCx};
pub use presets::{centered, fullscreen, sidebar, split, workspace};
pub use spec::{ShellSpec, SpecLayout, standard_frame};
pub use updater::Updater;
pub use width::settle_room;
