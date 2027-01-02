use proc_macro2::TokenStream;
use quote::quote;
use syn::{Attribute, Data, DeriveInput, Field, LitStr, Path, Result, spanned::Spanned};

pub fn expand(input: &DeriveInput) -> Result<TokenStream> {
    match &input.data {
        Data::Struct(_) => {}
        _ => {
            return Err(syn::Error::new(
                input.ident.span(),
                "#[derive(Persist)] can only be applied to a struct",
            ));
        }
    }
    if !input.generics.params.is_empty() {
        return Err(syn::Error::new(
            input.generics.span(),
            "#[derive(Persist)] does not support generic structs",
        ));
    }

    let args = PersistArgs::parse(&input.attrs, input.ident.span())?;
    let name = &input.ident;
    let mut persisted = Vec::new();
    let mut secrets: Vec<(syn::Ident, bool)> = Vec::new();
    if let Data::Struct(data) = &input.data {
        for field in &data.fields {
            if let Some(field_attr) = persist_field_attr(field)? {
                let Some(field_name) = &field.ident else {
                    return Err(syn::Error::new(
                        field.span(),
                        "persisted fields must be named",
                    ));
                };
                if field_attr.secret {
                    let optional = secret_kind(&field.ty)?;
                    secrets.push((field_name.clone(), optional));
                } else {
                    persisted.push((field_name.clone(), field.ty.clone()));
                }
            }
        }
    }
    if persisted.is_empty() && secrets.is_empty() {
        return Err(syn::Error::new(
            input.ident.span(),
            "#[derive(Persist)] requires at least one #[persist] field",
        ));
    }

    let write_fields: Vec<_> = persisted
        .iter()
        .map(|(field, ty)| {
            quote! { #field: &'a #ty }
        })
        .collect();
    let read_fields: Vec<_> = persisted
        .iter()
        .map(|(field, _)| {
            quote! { #[serde(default)] #field: ::greece_core::persistence::PersistValue }
        })
        .collect();
    let snapshot_fields: Vec<_> = persisted
        .iter()
        .map(|(field, _)| {
            quote! { #field: &self.#field }
        })
        .collect();
    let decode_fields: Vec<_> = persisted
        .iter()
        .map(|(field, ty)| {
            quote! {
                let #field: ::core::option::Option<#ty> = match __read.#field {
                    ::greece_core::persistence::PersistValue::Present(value) => ::core::option::Option::Some(
                        ::greece_core::serde_json::from_value(value).map_err(|error| {
                            ::greece_core::persistence::PersistError::Damaged(error.to_string())
                        })?
                    ),
                    ::greece_core::persistence::PersistValue::Missing => ::core::option::Option::None,
                };
            }
        })
        .collect();
    let assignments: Vec<_> = persisted
        .iter()
        .map(|(field, _)| {
            quote! {
                if let ::core::option::Option::Some(value) = #field {
                    self.#field = value;
                }
            }
        })
        .collect();
    let scope = match args.scope.as_str() {
        "app" => quote! { ::greece_core::persistence::Scope::App },
        "user" => quote! { ::greece_core::persistence::Scope::User },
        _ => unreachable!(),
    };
    let migrate = match args.migrate {
        Some(path) => quote! {
            fn migrate(
                from: u32,
                data: ::greece_core::serde_json::Value,
            ) -> ::core::result::Result<
                ::greece_core::serde_json::Value,
                ::greece_core::persistence::PersistError,
            >
            {
                fn __migration_message<__E: ::core::fmt::Display>(
                    error: __E,
                ) -> ::greece_core::persistence::PersistError {
                    ::greece_core::persistence::PersistError::Migration(
                        ::std::string::ToString::to_string(&error),
                    )
                }
                #path(from, data).map_err(__migration_message)
            }
        },
        None => quote! {},
    };
    let secret_code = secret_methods(&secrets);
    let key = &args.key;
    let version = args.version;
    let storage = &args.storage;

    Ok(quote! {
      const _: () = {
        const __KEY: &str = #key;
        const _: () = ::core::assert!(
            ::greece_core::persistence::valid_key(__KEY),
            "invalid #[persist(key = \"..\")]: use 1-48 chars of a-z, 0-9, `-`, `_`; no `--`; not a reserved Windows name",
        );
        impl ::greece_core::persistence::Persist for #name {
            const KEY: &'static str = __KEY;
            const VERSION: u32 = #version;
            const SCOPE: ::greece_core::persistence::Scope = #scope;
            const STORAGE: &'static str = #storage;

            fn snapshot(&self) -> ::core::result::Result<
                ::greece_core::serde_json::Value,
                ::greece_core::persistence::PersistError,
            > {
                #[derive(::greece_core::serde::Serialize)]
                #[serde(crate = "::greece_core::serde")]
                struct WriteMirror<'a> {
                    #(#write_fields,)*
                }
                let __value = WriteMirror {
                    #(#snapshot_fields,)*
                };
                ::greece_core::serde_json::to_value(__value).map_err(|error| {
                    ::greece_core::persistence::PersistError::Damaged(error.to_string())
                })
            }

            fn restore(
                &mut self,
                data: ::greece_core::serde_json::Value,
            ) -> ::core::result::Result<(), ::greece_core::persistence::PersistError> {
                #[derive(::greece_core::serde::Deserialize)]
                #[serde(crate = "::greece_core::serde")]
                struct ReadMirror {
                    #(#read_fields,)*
                }
                let __read: ReadMirror =
                    ::greece_core::serde_json::from_value(data).map_err(|error| {
                        ::greece_core::persistence::PersistError::Damaged(error.to_string())
                    })?;
                #(#decode_fields)*
                #(#assignments)*
                ::core::result::Result::Ok(())
            }

            #migrate
            #secret_code
        }
      };
    })
}

/// Returns `true` for `Option<String>`, `false` for `String`; anything else is an error.
fn secret_kind(ty: &syn::Type) -> Result<bool> {
    let last = match ty {
        syn::Type::Path(path) if path.qself.is_none() => path.path.segments.last(),
        _ => None,
    };
    if let Some(segment) = last {
        match (&segment.arguments, segment.ident.to_string().as_str()) {
            (syn::PathArguments::None, "String") => return Ok(false),
            (syn::PathArguments::AngleBracketed(args), "Option") if args.args.len() == 1 => {
                if let syn::GenericArgument::Type(syn::Type::Path(inner)) = &args.args[0] {
                    if inner.path.is_ident("String") {
                        return Ok(true);
                    }
                }
            }
            _ => {}
        }
    }
    Err(syn::Error::new(
        ty.span(),
        "`#[persist(secret)]` only works on `String` or `Option<String>` fields",
    ))
}

fn secret_methods(secrets: &[(syn::Ident, bool)]) -> TokenStream {
    if secrets.is_empty() {
        return quote! {};
    }
    let fields = secrets.iter().map(|(field, optional)| {
        let name = field.to_string();
        quote! { ::greece_core::persistence::SecretField { name: #name, optional: #optional } }
    });
    let taken = secrets.iter().map(|(field, optional)| {
        let name = field.to_string();
        if *optional {
            quote! { (#name, ::core::clone::Clone::clone(&self.#field)) }
        } else {
            quote! { (#name, ::core::option::Option::Some(::core::clone::Clone::clone(&self.#field))) }
        }
    });
    let puts = secrets.iter().map(|(field, optional)| {
        let name = field.to_string();
        if *optional {
            quote! { #name => self.#field = value, }
        } else {
            quote! {
                #name => if let ::core::option::Option::Some(value) = value {
                    self.#field = value;
                },
            }
        }
    });
    quote! {
        fn secrets() -> &'static [::greece_core::persistence::SecretField] {
            &[#(#fields,)*]
        }

        fn take_secrets(&self) -> ::std::vec::Vec<(
            &'static str,
            ::core::option::Option<::std::string::String>,
        )> {
            ::std::vec![#(#taken,)*]
        }

        fn put_secret(
            &mut self,
            name: &str,
            value: ::core::option::Option<::std::string::String>,
        ) {
            match name {
                #(#puts)*
                _ => {}
            }
        }
    }
}

struct PersistFieldArgs {
    secret: bool,
}

fn persist_field_attr(field: &Field) -> Result<Option<PersistFieldArgs>> {
    let mut result = None;
    for attr in field
        .attrs
        .iter()
        .filter(|attr| attr.path().is_ident("persist"))
    {
        if result.is_some() {
            return Err(syn::Error::new(
                attr.span(),
                "duplicate `persist` field attribute",
            ));
        }

        let mut secret = false;
        if !matches!(attr.meta, syn::Meta::Path(_)) {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("secret") {
                    secret = true;
                    Ok(())
                } else {
                    Err(meta.error("unsupported persist field attribute; expected `secret`"))
                }
            })?;
        }
        result = Some(PersistFieldArgs { secret });
    }
    Ok(result)
}

struct PersistArgs {
    key: LitStr,
    version: u32,
    migrate: Option<Path>,
    scope: String,
    storage: String,
}

impl PersistArgs {
    fn parse(attrs: &[Attribute], fallback_span: proc_macro2::Span) -> Result<Self> {
        let mut key = None;
        let mut version = 1;
        let mut migrate = None;
        let mut scope = "app".to_string();
        let mut storage = "default".to_string();

        for attr in attrs.iter().filter(|attr| attr.path().is_ident("persist")) {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("key") {
                    if key.is_some() {
                        return Err(meta.error("duplicate `key` persist attribute"));
                    }
                    key = Some(meta.value()?.parse::<LitStr>()?);
                    Ok(())
                } else if meta.path.is_ident("version") {
                    let lit = match meta.value()?.parse::<syn::Lit>()? {
                        syn::Lit::Int(lit) => lit,
                        other => {
                            return Err(syn::Error::new(
                                other.span(),
                                "`version` must be an integer literal, for example `version = 2`",
                            ));
                        }
                    };
                    version = lit.base10_parse().map_err(|_| {
                        syn::Error::new(lit.span(), "`version` must fit in a u32")
                    })?;
                    if version == 0 {
                        return Err(syn::Error::new(
                            lit.span(),
                            "`version` must be 1 or more (versions start at 1)",
                        ));
                    }
                    Ok(())
                } else if meta.path.is_ident("migrate") {
                    let lit = meta.value()?.parse::<LitStr>()?;
                    migrate = Some(lit.parse::<Path>().map_err(|_| {
                        syn::Error::new(lit.span(), "`migrate` must name a function")
                    })?);
                    Ok(())
                } else if meta.path.is_ident("scope") {
                    let lit = meta.value()?.parse::<LitStr>()?;
                    let value = lit.value();
                    if value == "screen" {
                        return Err(syn::Error::new(
                            lit.span(),
                            "`scope = \"screen\"` is not supported in v1: per-screen UI state is saved by the framework in ui.json",
                        ));
                    }
                    if value != "app" && value != "user" {
                        return Err(meta.error("`scope` must be `app` or `user`"));
                    }
                    scope = value;
                    Ok(())
                } else if meta.path.is_ident("storage") {
                    let lit = meta.value()?.parse::<LitStr>()?;
                    storage = lit.value();
                    Ok(())
                } else {
                    Err(meta.error("unsupported persist attribute"))
                }
            })?;
        }
        let key = key.ok_or_else(|| {
            syn::Error::new(
                attrs
                    .iter()
                    .find(|attr| attr.path().is_ident("persist"))
                    .map_or(fallback_span, syn::spanned::Spanned::span),
                "#[persist] requires `key = \"...\"`",
            )
        })?;
        Ok(Self {
            key,
            version,
            migrate,
            scope,
            storage,
        })
    }
}
