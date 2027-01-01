//! Ready-made shells. Each is a [`ShellSpec`](super::ShellSpec) built only
//! from public kit parts; adding one is adding a file.

mod centered;
mod fullscreen;
mod sidebar;
mod split;
mod workspace;

pub use centered::centered;
pub use fullscreen::{fullscreen, fullscreen_frame};
pub use sidebar::sidebar;
pub use split::split;
pub use workspace::workspace;
