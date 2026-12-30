//! Public facade for the Greece application framework.
//!
//! Applications depend on this crate and use the re-exported modules directly.

pub use greece_core as core;
pub use greece_macros as macros;
pub use greece_ui as ui;

#[allow(unused_imports)]
pub use greece_core::*;
#[allow(unused_imports)]
pub use greece_macros::*;
#[allow(unused_imports)]
pub use greece_ui::*;
