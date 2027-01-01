//! Expansion for `#[derive(Block)]` (design 3.1 and 3.2).

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, Ident, Type};

/// One level: its name, trait accessor, data struct, and parent chain.
struct Level {
    name: &'static str,
    accessor: &'static str,
    data: &'static str,
    /// Ancestors from the root down, excluding the level itself.
    ancestors: &'static [&'static str],
    overlay: bool,
}

const FRAME: Level = lv("Frame", "frame_mut", "FrameData", &[]);
const LEVELS: [Level; 8] = [
    FRAME,
    lv("Container", "container_mut", "ContainerData", &["Frame"]),
    lv("Control", "control_mut", "ControlData", &["Frame"]),
    lv("Pressable", "press_mut", "PressData", &["Frame", "Control"]),
    lv(
        "Chosen",
        "chosen_mut",
        "ChosenData",
        &["Frame", "Control", "Pressable"],
    ),
    lv(
        "Row",
        "row_mut",
        "RowData",
        &["Frame", "Control", "Pressable"],
    ),
    lv("FieldBox", "field_mut", "FieldData", &["Frame", "Control"]),
    Level {
        overlay: true,
        ..lv("Overlay", "overlay_mut", "OverlayData", &[])
    },
];

const fn lv(
    name: &'static str,
    accessor: &'static str,
    data: &'static str,
    ancestors: &'static [&'static str],
) -> Level {
    Level {
        name,
        accessor,
        data,
        ancestors,
        overlay: false,
    }
}

fn find(name: &str) -> Option<&'static Level> {
    LEVELS.iter().find(|l| l.name == name)
}

struct Rule {
    level: &'static Level,
    field: Ident,
    via: bool,
    span: Span,
}

fn parse_rule(attr: &syn::Attribute) -> syn::Result<Rule> {
    let (mut level, mut field, mut via) = (None, None, None);
    attr.parse_nested_meta(|m| {
        let key = m.path.get_ident().map(Ident::to_string).unwrap_or_default();
        let value: Ident = m.value()?.parse()?;
        match key.as_str() {
            "level" => level = Some(value),
            "field" => field = Some(value),
            "via" => via = Some(value),
            _ => return Err(m.error("unknown key, expected `level`, `field` or `via`")),
        }
        Ok(())
    })?;
    let level_ident =
        level.ok_or_else(|| syn::Error::new_spanned(attr, "#[block] needs `level = ..`"))?;
    let level = find(&level_ident.to_string()).ok_or_else(|| {
        syn::Error::new(
            level_ident.span(),
            "unknown block level, expected Frame, Container, Control, Pressable, Chosen, \
             Row, FieldBox or Overlay",
        )
    })?;
    let (field, via) = match (field, via) {
        (Some(_), Some(v)) => {
            return Err(syn::Error::new(
                v.span(),
                "use either `field` or `via`, not both",
            ));
        }
        (Some(f), None) => (f, false),
        (None, Some(v)) => (v, true),
        (None, None) => (Ident::new("base", level_ident.span()), false),
    };
    Ok(Rule {
        level,
        field,
        via,
        span: level_ident.span(),
    })
}

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream> {
    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new(
            input.ident.span(),
            "#[derive(Block)] can only be applied to a struct",
        ));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(syn::Error::new(
            input.ident.span(),
            "#[derive(Block)] needs a struct with named fields",
        ));
    };

    let rules = input
        .attrs
        .iter()
        .filter(|a| a.path().is_ident("block"))
        .map(parse_rule)
        .collect::<syn::Result<Vec<_>>>()?;
    if rules.is_empty() {
        return Err(syn::Error::new(
            input.ident.span(),
            "#[derive(Block)] needs `#[block(level = ..)]`",
        ));
    }

    let mut chain_seen = false;
    let mut overlay_seen = false;
    for (i, r) in rules.iter().enumerate() {
        let seen = if r.level.overlay {
            &mut overlay_seen
        } else {
            &mut chain_seen
        };
        if *seen {
            let what = if r.level.overlay {
                "`Overlay`"
            } else {
                "control-chain"
            };
            return Err(syn::Error::new(
                r.span,
                format!("at most one {what} #[block] attribute is allowed"),
            ));
        }
        *seen = true;
        if rules[..i].iter().any(|p| p.field == r.field) {
            return Err(syn::Error::new(
                r.field.span(),
                "a field can back only one #[block] attribute",
            ));
        }
        let Some(f) = fields
            .named
            .iter()
            .find(|f| f.ident.as_ref() == Some(&r.field))
        else {
            return Err(syn::Error::new(
                r.field.span(),
                format!("missing field `{}`", r.field),
            ));
        };
        if !r.via && !type_is(&f.ty, r.level.data) {
            return Err(syn::Error::new_spanned(
                &f.ty,
                format!("field `{}` must have type `{}`", r.field, r.level.data),
            ));
        }
    }

    let name = &input.ident;
    let (impl_g, ty_g, where_c) = input.generics.split_for_impl();
    let mut out = TokenStream::new();
    for r in &rules {
        let field = &r.field;
        for l in r
            .level
            .ancestors
            .iter()
            .filter_map(|a| find(a))
            .chain([r.level])
        {
            let tr = format_ident!("{}", l.name);
            let acc = format_ident!("{}", l.accessor);
            let data = format_ident!("{}", l.data);
            let body = if r.via {
                quote! { ::greece_ui::blocks::#tr::#acc(&mut self.#field) }
            } else {
                quote! { ::core::convert::AsMut::<::greece_ui::blocks::#data>::as_mut(&mut self.#field) }
            };
            out.extend(quote! {
                impl #impl_g ::greece_ui::blocks::#tr for #name #ty_g #where_c {
                    fn #acc(&mut self) -> &mut ::greece_ui::blocks::#data { #body }
                }
            });
        }
    }
    Ok(out)
}

fn type_is(ty: &Type, data: &str) -> bool {
    match ty {
        Type::Path(p) => p.path.segments.last().is_some_and(|s| s.ident == data),
        Type::Group(g) => type_is(&g.elem, data),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse_quote;

    fn out(input: DeriveInput) -> Result<String, String> {
        expand(&input)
            .map(|t| t.to_string())
            .map_err(|e| e.to_string())
    }

    #[test]
    fn unknown_level_is_rejected() {
        let e = out(parse_quote! { #[block(level = Bogus)] struct A { base: X } }).unwrap_err();
        assert!(e.contains("unknown block level"), "{e}");
    }

    #[test]
    fn missing_field_is_rejected() {
        let e = out(parse_quote! { #[block(level = Frame)] struct A { other: FrameData } })
            .unwrap_err();
        assert!(e.contains("missing field `base`"), "{e}");
    }

    #[test]
    fn wrong_field_type_is_rejected() {
        let e = out(parse_quote! { #[block(level = Frame)] struct A { base: u8 } }).unwrap_err();
        assert!(e.contains("must have type `FrameData`"), "{e}");
    }

    #[test]
    fn two_chain_attributes_are_rejected() {
        let e = out(parse_quote! {
            #[block(level = Control, field = a)]
            #[block(level = Pressable, field = b)]
            struct A { a: ControlData, b: PressData }
        })
        .unwrap_err();
        assert!(e.contains("control-chain"), "{e}");
    }

    #[test]
    fn two_overlay_attributes_are_rejected() {
        let e = out(parse_quote! {
            #[block(level = Overlay, field = a)]
            #[block(level = Overlay, field = b)]
            struct A { a: OverlayData, b: OverlayData }
        })
        .unwrap_err();
        assert!(e.contains("`Overlay`"), "{e}");
    }

    #[test]
    fn shared_field_is_rejected() {
        let e = out(parse_quote! {
            #[block(level = Control)]
            #[block(level = Overlay)]
            struct A { base: ControlData }
        })
        .unwrap_err();
        assert!(e.contains("only one"), "{e}");
    }

    #[test]
    fn field_and_via_together_are_rejected() {
        let e = out(parse_quote! {
            #[block(level = Control, field = a, via = b)] struct A { a: ControlData, b: X }
        })
        .unwrap_err();
        assert!(e.contains("not both"), "{e}");
    }

    #[test]
    fn row_emits_four_impls() {
        let s = out(parse_quote! { #[block(level = Row)] struct A { base: RowData } }).unwrap();
        // The token string puts spaces around `::`.
        let s = s.replace(' ', "");
        assert_eq!(s.matches("impl::greece_ui").count(), 4, "{s}");
    }

    #[test]
    fn overlay_emits_no_frame() {
        let s =
            out(parse_quote! { #[block(level = Overlay)] struct A { base: OverlayData } }).unwrap();
        assert!(!s.contains("Frame"), "{s}");
    }
}
