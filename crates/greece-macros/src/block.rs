//! `#[derive(Block)]` expansion. Stub in phase 0; phase 1 (agent B2) fills it.

use proc_macro2::TokenStream;
use syn::DeriveInput;

pub fn expand(_input: &DeriveInput) -> syn::Result<TokenStream> {
    Ok(TokenStream::new())
}
