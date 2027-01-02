//! Expansion for `#[derive(Screen)]`.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Expr, LitBool, LitStr, Path, Token, spanned::Spanned};

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream> {
    match &input.data {
        Data::Struct(_) => {}
        _ => {
            return Err(syn::Error::new(
                input.ident.span(),
                "#[derive(Screen)] can only be applied to a struct",
            ));
        }
    };

    if !input.generics.params.is_empty() {
        return Err(syn::Error::new(
            input.generics.span(),
            "#[derive(Screen)] does not support generic structs",
        ));
    }

    let name = &input.ident;
    let args = ScreenArgs::parse(&input.attrs)?;

    let route = args.route.ok_or_else(|| {
        syn::Error::new(
            name.span(),
            "#[derive(Screen)] requires a route: `#[screen(route = AppRoute::Variant)]`",
        )
    })?;

    let shell = match args.shell {
        Some(name) => quote! {
            ::greece_core::shell::ShellId::from_name(#name)
        },
        None => quote! {
            __route.shell()
        },
    };

    let construct = match args.init {
        Some(init) => quote! {
            let __screen: Self = #init(__cx);
        },
        None => quote! {
            let __screen: Self = ::core::default::Default::default();
        },
    };

    let eager = args.eager;
    let name_expr = match args.id {
        Some(id) => quote! { #id },
        None => quote! {{
            // Default name: "<module>::Enum::Variant". It is leaked once per
            // registration, which happens once at startup.
            fn __route_name<R>(route: &R) -> &'static str
            where
                R: ::greece_core::routing::Route + ::greece_core::routing::RouteRegistration,
            {
                let key = ::greece_core::routing::Route::route_key(route);
                R::route_entries()
                    .into_iter()
                    .find(|(entry, _)| *entry == key)
                    .map_or("", |(_, name)| name)
            }
            let __joined = ::std::format!("{}::{}", ::core::module_path!(), __route_name(&__route));
            &*::std::boxed::Box::leak(__joined.into_boxed_str())
        }},
    };

    Ok(quote! {
        impl #name {
            /// Construct the GPUI entity for this screen.
            pub fn factory(
                __cx: &mut ::greece_core::gpui::App,
            ) -> ::greece_core::gpui::AnyView {
                #construct
                ::greece_core::gpui::AnyView::from(__cx.new(|_| __screen))
            }

            /// Build the registration record used by `App::route`.
            pub fn screen_reg() -> ::greece_core::screen::ScreenReg {
                let __route = #route;
                let __route_for_factory = ::core::clone::Clone::clone(&__route);
                ::greece_core::screen::ScreenReg {
                    name: #name_expr,
                    key: ::greece_core::routing::Route::route_key(&__route),
                    shell: #shell,
                    factory: ::std::boxed::Box::new(Self::factory),
                    eager: #eager,
                    nav: ::core::option::Option::None,
                    route_factory: ::core::option::Option::Some(::std::sync::Arc::new(
                        move || -> ::std::boxed::Box<dyn ::greece_core::routing::AnyRoute> {
                            ::std::boxed::Box::new(::core::clone::Clone::clone(&__route_for_factory))
                        },
                    )),
                }
            }
        }
    })
}

struct ScreenArgs {
    route: Option<Expr>,
    shell: Option<LitStr>,
    eager: bool,
    init: Option<Path>,
    id: Option<LitStr>,
}

impl ScreenArgs {
    fn parse(attrs: &[syn::Attribute]) -> syn::Result<Self> {
        let mut args = Self {
            route: None,
            shell: None,
            eager: false,
            init: None,
            id: None,
        };

        for attr in attrs.iter().filter(|attr| attr.path().is_ident("screen")) {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("route") {
                    if args.route.is_some() {
                        return Err(meta.error("duplicate `route` screen attribute"));
                    }
                    args.route = Some(meta.value()?.parse::<Expr>()?);
                    Ok(())
                } else if meta.path.is_ident("shell") {
                    if args.shell.is_some() {
                        return Err(meta.error("duplicate `shell` screen attribute"));
                    }
                    args.shell = Some(meta.value()?.parse::<LitStr>()?);
                    Ok(())
                } else if meta.path.is_ident("eager") {
                    args.eager = parse_bool_flag(&meta)?;
                    Ok(())
                } else if meta.path.is_ident("id") {
                    if args.id.is_some() {
                        return Err(meta.error("duplicate `id` screen attribute"));
                    }
                    args.id = Some(meta.value()?.parse::<LitStr>()?);
                    Ok(())
                } else if meta.path.is_ident("init") {
                    if args.init.is_some() {
                        return Err(meta.error("duplicate `init` screen attribute"));
                    }
                    let lit = meta.value()?.parse::<LitStr>()?;
                    let path = syn::parse_str::<Path>(&lit.value()).map_err(|_| {
                        syn::Error::new(lit.span(), "`init` must name a constructor function")
                    })?;
                    args.init = Some(path);
                    Ok(())
                } else {
                    Err(meta.error(
                        "unsupported screen attribute; expected `route`, `shell`, `eager`, `init`, or `id`",
                    ))
                }
            })?;
        }

        Ok(args)
    }
}

fn parse_bool_flag(meta: &syn::meta::ParseNestedMeta<'_>) -> syn::Result<bool> {
    if meta.input.peek(Token![=]) {
        Ok(meta.value()?.parse::<LitBool>()?.value)
    } else {
        Ok(true)
    }
}
