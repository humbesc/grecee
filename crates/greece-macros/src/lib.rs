//! Derive macros for Greece applications.
//!
//! The derives emit code against the `greece_core` crate. They intentionally
//! live in a standalone proc-macro crate so `greece-core`, `greece-ui`, and
//! applications can use them without creating a dependency cycle.
//!
//! ## Required `greece_core` API
//!
//! The generated code expects the following runtime surface. The derive tests
//! in `tests/derive_macros.rs` mirror it with local stubs.
//!
//! ### Routing (`greece_core::routing`)
//!
//! `Route` and `AnyRoute` keep the signatures in `routing.rs`. The derive also
//! emits an impl of a small `RouteRegistration` trait, which must be added to
//! the routing module:
//!
//! ```ignore
//! pub trait RouteRegistration {
//!     fn route_entries() -> Vec<(RouteKey, &'static str)>;
//!
//!     fn assert_registered(is_registered: impl Fn(RouteKey) -> bool)
//!     where
//!         Self: Sized,
//!     {
//!         for (key, name) in Self::route_entries() {
//!             assert!(
//!                 is_registered(key),
//!                 "greece: route variant `{}` has no registered screen",
//!                 name
//!             );
//!         }
//!     }
//! }
//! ```
//!
//! `App::run` uses `route_entries()`/`assert_registered()` to check that every
//! variant has a `ScreenReg` and to panic with the missing variant's name.
//!
//! ### Shells (`greece_core::shell`)
//!
//! ```ignore
//! pub struct ShellId { /* ... */ }
//! impl ShellId {
//!     pub const fn from_name(name: &'static str) -> Self;
//!     pub const fn name(self) -> &'static str;
//! }
//! impl Default for ShellId { /* the default workspace shell */ }
//! ```
//!
//! The macro only needs `from_name` for `#[route(shell = "Name")]` and
//! `Default` for variants without an override. Shell registration can keep a
//! type-based identity as long as names compare equal.
//!
//! ### Screens (`greece_core::screen`)
//!
//! ```ignore
//! pub struct ScreenReg {
//!     pub key: RouteKey,
//!     pub shell: ShellId,
//!     pub factory: Box<dyn Fn(&mut App) -> AnyView>,
//!     pub eager: bool,
//! }
//! ```
//!
//! ### Stores (`greece_core::store`)
//!
//! ```ignore
//! pub struct StoreDef {
//!     pub type_id: TypeId,
//!     pub deps: Vec<TypeId>,
//!     pub factory: Box<dyn Fn(&mut App)>,
//!     pub on_session_end: Option<Box<dyn Fn(&mut App)>>,
//! }
//!
//! pub trait Store: Sized + 'static {
//!     fn create(cx: &mut App) -> Entity<Self>;
//!     fn install(cx: &mut App, entity: Entity<Self>);
//!
//!     fn deps() -> Vec<TypeId> { Vec::new() }
//!     fn has_session_end_hook() -> bool { false }
//!     fn on_session_end(cx: &mut App) {}
//!     fn store_def() -> StoreDef { /* uses create/install */ }
//! }
//! ```
//!
//! `greece-core` must also re-export `gpui` (`pub use gpui;` in `lib.rs`) so
//! generated code can name `greece_core::gpui::{App, Entity, Context, AnyView,
//! Global}`. The `greece` facade must re-export the three derives, either
//! explicitly (`pub use greece_macros::{Route, Screen, Store};`) or through its
//! existing `pub use greece_macros::*;`.

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

mod block;
mod persist;
mod route;
mod screen;
mod store;

/// Derive a typed route enum.
///
/// Supported variant attributes:
///
/// ```ignore
/// #[route(shell = "Fullscreen")]
/// ```
#[proc_macro_derive(Route, attributes(route))]
pub fn derive_route(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    route::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Derive the registration boilerplate for a screen.
///
/// Supported struct attributes:
///
/// ```ignore
/// #[screen(route = AppRoute::Home, shell = "Workspace", eager)]
/// #[screen(route = AppRoute::Settings, init = "SettingsScreen::new")]
/// ```
///
/// `route` is required. `shell` overrides the route's shell, `eager` defaults
/// to `false`, and `init` names a constructor called as `init(cx)`. Without
/// `init`, the screen type must implement `Default`.
#[proc_macro_derive(Screen, attributes(screen))]
pub fn derive_screen(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    screen::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Derive the GPUI entity/global wiring for a store.
///
/// Supported struct attributes:
///
/// ```ignore
/// #[greece(on_session_end = "clear")]
/// #[greece(init = "PlayerStore::new")]
/// ```
///
/// Without `init`, the store type must implement `Default`. The `on_session_end`
/// method is called with `(&mut self, &mut Context<Self>)`.
#[proc_macro_derive(Store, attributes(greece))]
pub fn derive_store(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    store::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Derive JSON persistence for a store struct.
#[proc_macro_derive(Persist, attributes(persist))]
pub fn derive_persist(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    persist::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Derive the level accessors and ancestor impls of a block (stub until phase 1).
///
/// ```ignore
/// #[derive(IntoElement, Block)]
/// #[block(level = Pressable)]
/// ```
#[proc_macro_derive(Block, attributes(block))]
pub fn derive_block(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    block::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
