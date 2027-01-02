//! Expansion for `#[derive(Store)]`.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, LitStr, Path, spanned::Spanned};

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream> {
    match &input.data {
        Data::Struct(_) => {}
        _ => {
            return Err(syn::Error::new(
                input.ident.span(),
                "#[derive(Store)] can only be applied to a struct",
            ));
        }
    }

    if !input.generics.params.is_empty() {
        return Err(syn::Error::new(
            input.generics.span(),
            "#[derive(Store)] does not support generic structs",
        ));
    }

    let name = &input.ident;
    let args = StoreArgs::parse(&input.attrs)?;
    let global_ident = format_ident!("__GreeceStoreGlobal_{}", name);

    let create = match args.init {
        Some(init) => quote! {
            fn create(
                __cx: &mut ::greece_core::gpui::App,
            ) -> ::greece_core::gpui::Entity<Self> {
                __cx.new(|__cx| #init(__cx))
            }
        },
        None => quote! {
            fn create(
                __cx: &mut ::greece_core::gpui::App,
            ) -> ::greece_core::gpui::Entity<Self> {
                __cx.new(|_| ::core::default::Default::default())
            }
        },
    };

    let on_session_end = args.on_session_end.map(|method| {
        let call = if method.segments.len() == 1 && method.leading_colon.is_none() {
            quote! { __this.#method(__cx) }
        } else {
            quote! { #method(__this, __cx) }
        };

        quote! {
            fn has_session_end_hook() -> bool {
                true
            }

            fn on_session_end(__cx: &mut ::greece_core::gpui::App) {
                let __entity = Self::global(__cx);
                __entity.update(__cx, |__this, __cx| {
                    #call;
                });
            }
        }
    });
    let deps_impl = if args.deps.is_empty() {
        quote! {}
    } else {
        let deps = &args.deps;
        quote! {
            fn deps() -> ::std::vec::Vec<::core::any::TypeId> {
                ::std::vec![#(::core::any::TypeId::of::<#deps>(),)*]
            }
        }
    };

    Ok(quote! {
        #[doc(hidden)]
        #[allow(non_camel_case_types)]
        pub struct #global_ident {
            pub entity: ::greece_core::gpui::Entity<#name>,
        }

        impl ::greece_core::gpui::Global for #global_ident {}

        impl #name {
            /// Return the registered store entity.
            pub fn global(
                __cx: &::greece_core::gpui::App,
            ) -> ::greece_core::gpui::Entity<Self> {
                __cx.global::<#global_ident>().entity.clone()
            }

            /// Mutate the registered store entity.
            pub fn update_global(
                __cx: &mut ::greece_core::gpui::App,
                __f: impl ::core::ops::FnOnce(
                    &mut Self,
                    &mut ::greece_core::gpui::Context<Self>,
                ),
            ) {
                Self::global(__cx).update(__cx, __f);
            }
        }

        impl ::greece_core::store::Store for #name {
            #create

            fn install(
                __cx: &mut ::greece_core::gpui::App,
                __entity: ::greece_core::gpui::Entity<Self>,
            ) {
                __cx.set_global(#global_ident { entity: __entity });
            }

            #deps_impl
            #on_session_end
        }
    })
}

struct StoreArgs {
    init: Option<Path>,
    on_session_end: Option<Path>,
    deps: Vec<Path>,
}

impl StoreArgs {
    fn parse(attrs: &[syn::Attribute]) -> syn::Result<Self> {
        let mut args = Self {
            init: None,
            on_session_end: None,
            deps: Vec::new(),
        };

        for attr in attrs.iter().filter(|attr| attr.path().is_ident("greece")) {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("on_session_end") {
                    if args.on_session_end.is_some() {
                        return Err(meta.error("duplicate `on_session_end` store attribute"));
                    }
                    let name = meta.value()?.parse::<LitStr>()?;
                    let path = syn::parse_str::<Path>(&name.value()).map_err(|_| {
                        syn::Error::new(name.span(), "`on_session_end` must name a method")
                    })?;
                    args.on_session_end = Some(path);
                    Ok(())
                } else if meta.path.is_ident("init") {
                    if args.init.is_some() {
                        return Err(meta.error("duplicate `init` store attribute"));
                    }
                    let lit = meta.value()?.parse::<LitStr>()?;
                    let path = syn::parse_str::<Path>(&lit.value()).map_err(|_| {
                        syn::Error::new(lit.span(), "`init` must name a constructor function")
                    })?;
                    args.init = Some(path);
                    Ok(())
                } else if meta.path.is_ident("deps") {
                    let lit = meta.value()?.parse::<LitStr>()?;
                    for item in lit
                        .value()
                        .split(',')
                        .map(str::trim)
                        .filter(|item| !item.is_empty())
                    {
                        let path = syn::parse_str::<Path>(item).map_err(|_| {
                            syn::Error::new(lit.span(), "`deps` must contain comma-separated paths")
                        })?;
                        args.deps.push(path);
                    }
                    Ok(())
                } else {
                    Err(meta.error(
                        "unsupported store attribute; expected `on_session_end`, `init`, or `deps`",
                    ))
                }
            })?;
        }

        Ok(args)
    }
}
