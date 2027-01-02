//! Public facade for the Greece application framework.
//!
//! Applications depend on this crate and use the re-exported modules directly.
//! The facade also installs the bridges that connect `greece-core` extension
//! points to `greece-ui` without reversing the dependency direction.

pub use greece_core as core;
pub use greece_macros as macros;
pub use greece_ui as ui;

#[allow(unused_imports)]
pub use greece_core::*;
#[allow(unused_imports)]
pub use greece_macros::*;
#[allow(unused_imports)]
pub use greece_ui::*;

// Both crates export `layout`, `motion` and `overlay` modules; pick one explicitly so the
// glob re-exports above are not ambiguous. Core's `motion` is a re-export of
// the UI one.
pub use greece_core::{layout, overlay};
pub use greece_ui::motion;

pub use greece_core::persistence::{
    FileStorage, MemorySecrets, MemoryStorage, Persist, SecretStore, Storage, secrets_available,
};

/// Used by `#[derive(Persist)]` (`crate = "::greece::__private::greece_core"`).
#[doc(hidden)]
pub mod __private {
    pub use greece_core;
}

mod facade;

pub use facade::{App, install};
