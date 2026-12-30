//! Expansion for `#[derive(Route)]`.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Attribute, Data, DeriveInput, Fields, LitStr, spanned::Spanned};

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream> {
    let data = match &input.data {
        Data::Enum(data) => data,
        _ => {
            return Err(syn::Error::new(
                input.ident.span(),
                "#[derive(Route)] can only be applied to an enum",
            ));
        }
    };

    if !input.generics.params.is_empty() {
        return Err(syn::Error::new(
            input.generics.span(),
            "#[derive(Route)] does not support generic enums",
        ));
    }

    let name = &input.ident;
    let mut key_arms = Vec::new();
    let mut shell_arms = Vec::new();
    let mut shell_name_arms = Vec::new();
    let mut entries = Vec::new();

    for (index, variant) in data.variants.iter().enumerate() {
        let variant_ident = &variant.ident;
        let pattern = match &variant.fields {
            Fields::Unit => quote!(Self::#variant_ident),
            Fields::Named(_) => quote!(Self::#variant_ident { .. }),
            Fields::Unnamed(_) => quote!(Self::#variant_ident(..)),
        };
        let full_name = format!("{}::{}", name, variant_ident);
        let shell = shell_for_variant(&variant.attrs)?;
        let shell_id = shell.id;
        let shell_name = shell.name;

        key_arms.push(quote! {
            #pattern => ::greece_core::routing::RouteKey::new(__type_id, #index)
        });
        shell_name_arms.push(quote! {
            #pattern => #shell_name
        });
        shell_arms.push(quote! {
            #pattern => #shell_id
        });
        entries.push(quote! {
            (
                ::greece_core::routing::RouteKey::new(__type_id, #index),
                #full_name,
            )
        });
    }

    Ok(quote! {
        impl ::greece_core::routing::Route for #name {
            fn route_key(&self) -> ::greece_core::routing::RouteKey {
                let __type_id = ::core::any::TypeId::of::<Self>();
                match self {
                    #(#key_arms,)*
                }
            }
        }

        impl ::greece_core::routing::RouteRegistration for #name {
            fn route_entries() -> ::std::vec::Vec<(
                ::greece_core::routing::RouteKey,
                &'static str,
            )> {
                let __type_id = ::core::any::TypeId::of::<Self>();
                ::std::vec![#(#entries),*]
            }
        }

        impl ::greece_core::routing::AnyRoute for #name {
            fn route_key(&self) -> ::greece_core::routing::RouteKey {
                <Self as ::greece_core::routing::Route>::route_key(self)
            }

            fn as_any(&self) -> &dyn ::core::any::Any {
                self
            }

            fn into_any(
                self: ::std::boxed::Box<Self>,
            ) -> ::std::boxed::Box<dyn ::core::any::Any> {
                self
            }

            fn eq_route(&self, other: &dyn ::greece_core::routing::AnyRoute) -> bool {
                other.as_any().downcast_ref::<Self>() == ::core::option::Option::Some(self)
            }
        }

        impl #name {
            /// The stable key for this route value.
            pub fn key(&self) -> ::greece_core::routing::RouteKey {
                <Self as ::greece_core::routing::Route>::route_key(self)
            }

            /// The shell declared by this variant's `#[route(shell = "...")]`.
            pub fn shell(&self) -> ::greece_core::shell::ShellId {
                match self {
                    #(#shell_arms,)*
                }
            }

            /// The declared shell name, or `None` for the default shell.
            pub fn shell_name(&self) -> ::core::option::Option<&'static str> {
                match self {
                    #(#shell_name_arms,)*
                }
            }

            /// Every route variant, in declaration order, with its display name.
            pub fn route_entries() -> ::std::vec::Vec<(
                ::greece_core::routing::RouteKey,
                &'static str,
            )> {
                <Self as ::greece_core::routing::RouteRegistration>::route_entries()
            }

            /// Every route key, in declaration order.
            pub fn route_keys() -> ::std::vec::Vec<::greece_core::routing::RouteKey> {
                <Self>::route_entries()
                    .into_iter()
                    .map(|(__key, _)| __key)
                    .collect()
            }

            /// Panic naming the first variant with no registered screen.
            pub fn assert_registered(
                is_registered: impl ::core::ops::Fn(
                    ::greece_core::routing::RouteKey,
                ) -> bool,
            ) {
                <Self as ::greece_core::routing::RouteRegistration>::assert_registered(
                    is_registered,
                )
            }
        }
    })
}

struct ShellMapping {
    /// Expression producing the `ShellId`.
    id: TokenStream,
    /// Expression producing the `Option<&'static str>` name.
    name: TokenStream,
}

fn shell_for_variant(attrs: &[Attribute]) -> syn::Result<ShellMapping> {
    let mut shell: Option<LitStr> = None;

    for attr in attrs.iter().filter(|attr| attr.path().is_ident("route")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("shell") {
                if shell.is_some() {
                    return Err(meta.error("duplicate `shell` route attribute"));
                }
                shell = Some(meta.value()?.parse::<LitStr>()?);
                Ok(())
            } else {
                Err(meta.error("unsupported route attribute; expected `shell = \"Name\"`"))
            }
        })?;
    }

    Ok(match shell {
        Some(name) => ShellMapping {
            id: quote! {
                ::greece_core::shell::ShellId::from_name(#name)
            },
            name: quote! {
                ::core::option::Option::Some(#name)
            },
        },
        None => ShellMapping {
            id: quote! {
                ::greece_core::shell::ShellId::default()
            },
            name: quote! {
                ::core::option::Option::None
            },
        },
    })
}
