//! `#[derive(Aip132Order)]` codegen.

use std::collections::BTreeSet;

use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, GenericArgument, PathArguments, Type};

use crate::attributes::{diesel_table_name, named_fields};

#[derive(Default)]
struct StructOptions {
    default_order: Option<(syn::LitStr, Vec<ParsedSpec>)>,
    tie_breaker: Option<(syn::LitStr, Vec<ParsedSpec>)>,
}

#[derive(Default)]
struct FieldOptions {
    skip: bool,
    rename: Option<String>,
    adapter: Option<syn::Path>,
    jsonb: bool,
    nulls: Option<NullsSpec>,
}

#[derive(Clone, Copy)]
enum DirectionSpec {
    Asc,
    Desc,
}

#[derive(Clone, Copy)]
enum NullsSpec {
    First,
    Last,
}

struct ParsedSpec {
    path: Vec<String>,
    direction: DirectionSpec,
    nulls: Option<NullsSpec>,
}

pub(super) fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    let table = diesel_table_name(&input)?;
    let struct_opts = parse_struct_options(&input)?;
    let fields = named_fields(&input, "Aip132Order")?;
    let model = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let mut exposed_names = BTreeSet::new();
    let mut match_arms = Vec::new();
    let mut seen_exposed = BTreeSet::new();

    for field in &fields.named {
        let opts = parse_field_options(field)?;
        if opts.skip {
            continue;
        }
        let ident = field.ident.as_ref().unwrap();
        let exposed = opts.rename.unwrap_or_else(|| ident.to_string());
        if !seen_exposed.insert(exposed.clone()) {
            return Err(syn::Error::new_spanned(
                ident,
                format!("duplicate exposed ordering field `{exposed}`"),
            ));
        }
        exposed_names.insert(exposed.clone());

        let (inner_ty, _nullable) = unwrap_option(&field.ty);
        let column = quote!(#table::#ident);
        let default_nulls = match opts.nulls {
            Some(NullsSpec::First) => {
                quote!(::core::option::Option::Some(
                    ::diesel_aip_132::NullsOrder::First
                ))
            }
            Some(NullsSpec::Last) => {
                quote!(::core::option::Option::Some(
                    ::diesel_aip_132::NullsOrder::Last
                ))
            }
            None => quote!(::core::option::Option::None),
        };
        let resolved_nulls = quote!(term.nulls.or(#default_nulls));

        let body = if let Some(adapter) = opts.adapter {
            quote! {
                <#adapter as ::diesel_aip_132::OrderAdapter<#table::#ident>>::order_expression(
                    #column,
                    &term.path[1..],
                    term.direction,
                    #resolved_nulls,
                )
            }
        } else if opts.jsonb || is_serde_json_value(inner_ty) {
            quote! {
                ::diesel_aip_132::jsonb::order_jsonb::<#inner_ty, _>(
                    #column,
                    &term.path[1..],
                    term.direction,
                    #resolved_nulls,
                )
            }
        } else {
            quote! {
                ::diesel_aip_132::diesel_helpers::order_column(
                    #column,
                    &term.path[1..],
                    term.direction,
                    #resolved_nulls,
                )
            }
        };

        match_arms.push(quote! {
            #exposed => { #body }
        });
    }

    if let Some((lit, specs)) = &struct_opts.default_order {
        validate_specs(lit, specs, &exposed_names, "default_order")?;
    }
    if let Some((lit, specs)) = &struct_opts.tie_breaker {
        validate_specs(lit, specs, &exposed_names, "tie_breaker")?;
    }

    let default_order_fn = match struct_opts.default_order {
        Some((_, specs)) => {
            let exprs = specs.iter().map(spec_tokens);
            quote! {
                fn default_order() -> ::core::option::Option<::std::vec::Vec<::diesel_aip_132::OrderTerm>> {
                    ::core::option::Option::Some(::std::vec![#(#exprs),*])
                }
            }
        }
        None => quote! {},
    };

    let tie_breaker_fn = match struct_opts.tie_breaker {
        Some((_, specs)) => {
            let exprs = specs.iter().map(spec_tokens);
            quote! {
                fn tie_breaker() -> ::core::option::Option<::std::vec::Vec<::diesel_aip_132::OrderTerm>> {
                    ::core::option::Option::Some(::std::vec![#(#exprs),*])
                }
            }
        }
        None => quote! {},
    };

    Ok(quote! {
        impl #impl_generics ::diesel_aip_132::Aip132Order for #model #ty_generics #where_clause {
            type Table = #table::table;

            fn compile_term(
                term: &::diesel_aip_132::OrderTerm,
            ) -> ::diesel_aip_132::anyhow::Result<::diesel_aip_132::Ordering<Self::Table>> {
                let root = term
                    .path
                    .first()
                    .map(::std::string::String::as_str)
                    .ok_or_else(|| ::diesel_aip_132::anyhow::anyhow!("empty ordering field path"))?;
                match root {
                    #(#match_arms)*
                    _ => ::diesel_aip_132::anyhow::bail!("unknown or disallowed ordering field `{}`", term.canonical_path()),
                }
            }

            #default_order_fn
            #tie_breaker_fn
        }

        impl #impl_generics #model #ty_generics #where_clause {
            /// Parse and compile an AIP-132 `order_by` string for this model.
            pub fn compile_order(
                input: &str,
            ) -> ::diesel_aip_132::anyhow::Result<
                ::core::option::Option<::diesel_aip_132::Ordering<#table::table>>,
            > {
                <Self as ::diesel_aip_132::Aip132Order>::compile_order(input)
            }

            /// Parse and compile an AIP-132 `order_by` string with explicit options.
            pub fn compile_order_with_options(
                input: &str,
                options: ::diesel_aip_132::ParseOptions,
            ) -> ::diesel_aip_132::anyhow::Result<
                ::core::option::Option<::diesel_aip_132::Ordering<#table::table>>,
            > {
                <Self as ::diesel_aip_132::Aip132Order>::compile_order_with_options(input, options)
            }
        }
    })
}

fn spec_tokens(spec: &ParsedSpec) -> TokenStream {
    let segs = spec
        .path
        .iter()
        .map(|s| quote!(::std::string::String::from(#s)));
    let dir = match spec.direction {
        DirectionSpec::Asc => quote!(::diesel_aip_132::Direction::Asc),
        DirectionSpec::Desc => quote!(::diesel_aip_132::Direction::Desc),
    };
    let nulls = match spec.nulls {
        Some(NullsSpec::First) => {
            quote!(::core::option::Option::Some(
                ::diesel_aip_132::NullsOrder::First
            ))
        }
        Some(NullsSpec::Last) => {
            quote!(::core::option::Option::Some(
                ::diesel_aip_132::NullsOrder::Last
            ))
        }
        None => quote!(::core::option::Option::None),
    };
    quote! {
        ::diesel_aip_132::OrderTerm {
            path: ::std::vec![#(#segs),*],
            direction: #dir,
            nulls: #nulls,
        }
    }
}

fn parse_struct_options(input: &DeriveInput) -> syn::Result<StructOptions> {
    let mut opts = StructOptions::default();
    for attr in &input.attrs {
        if !attr.path().is_ident("aip132") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("default_order") {
                if opts.default_order.is_some() {
                    return Err(meta.error("duplicate `default_order`"));
                }
                let lit: syn::LitStr = meta.value()?.parse()?;
                let specs = parse_spec_list(&lit, "default_order")?;
                opts.default_order = Some((lit, specs));
                Ok(())
            } else if meta.path.is_ident("tie_breaker") {
                if opts.tie_breaker.is_some() {
                    return Err(meta.error("duplicate `tie_breaker`"));
                }
                let lit: syn::LitStr = meta.value()?.parse()?;
                let specs = parse_spec_list(&lit, "tie_breaker")?;
                opts.tie_breaker = Some((lit, specs));
                Ok(())
            } else {
                Err(meta.error(
                    "expected `default_order = \"...\"` or `tie_breaker = \"...\"` on struct",
                ))
            }
        })?;
    }
    Ok(opts)
}

fn parse_field_options(field: &syn::Field) -> syn::Result<FieldOptions> {
    let mut opts = FieldOptions::default();
    for attr in &field.attrs {
        if !attr.path().is_ident("aip132") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("skip") {
                opts.skip = true;
                Ok(())
            } else if meta.path.is_ident("jsonb") {
                opts.jsonb = true;
                Ok(())
            } else if meta.path.is_ident("rename") {
                if opts.rename.is_some() {
                    return Err(meta.error("duplicate `rename`"));
                }
                let lit: syn::LitStr = meta.value()?.parse()?;
                validate_ident(&lit, &lit.value())?;
                opts.rename = Some(lit.value());
                Ok(())
            } else if meta.path.is_ident("adapter") {
                if opts.adapter.is_some() {
                    return Err(meta.error("duplicate `adapter`"));
                }
                opts.adapter = Some(meta.value()?.parse::<syn::Path>()?);
                Ok(())
            } else if meta.path.is_ident("nulls_first") {
                if opts.nulls.is_some() {
                    return Err(meta.error("duplicate `nulls` ordering attribute"));
                }
                opts.nulls = Some(NullsSpec::First);
                Ok(())
            } else if meta.path.is_ident("nulls_last") {
                if opts.nulls.is_some() {
                    return Err(meta.error("duplicate `nulls` ordering attribute"));
                }
                opts.nulls = Some(NullsSpec::Last);
                Ok(())
            } else if meta.path.is_ident("nulls") {
                if opts.nulls.is_some() {
                    return Err(meta.error("duplicate `nulls` ordering attribute"));
                }
                let lit: syn::LitStr = meta.value()?.parse()?;
                opts.nulls = Some(match lit.value().to_ascii_lowercase().as_str() {
                    "first" => NullsSpec::First,
                    "last" => NullsSpec::Last,
                    _ => return Err(syn::Error::new_spanned(lit, "expected \"first\" or \"last\"")),
                });
                Ok(())
            } else {
                Err(meta.error(
                    "expected one of `skip`, `jsonb`, `rename = \"...\"`, `adapter = path`, `nulls = \"first\"|\"last\"`, `nulls_first`, `nulls_last`",
                ))
            }
        })?;
    }

    if opts.skip
        && (opts.rename.is_some() || opts.adapter.is_some() || opts.jsonb || opts.nulls.is_some())
    {
        return Err(syn::Error::new_spanned(
            field,
            "`#[aip132(skip)]` cannot be combined with other `aip132` field attributes",
        ));
    }
    if opts.adapter.is_some() && opts.jsonb {
        return Err(syn::Error::new_spanned(
            field,
            "`#[aip132(adapter = ...)]` cannot be combined with `#[aip132(jsonb)]`",
        ));
    }

    Ok(opts)
}

fn parse_spec_list(lit: &syn::LitStr, attr_name: &str) -> syn::Result<Vec<ParsedSpec>> {
    let raw = lit.value();
    if raw.trim().is_empty() {
        return Err(syn::Error::new_spanned(
            lit,
            format!("`{attr_name}` cannot be empty"),
        ));
    }

    let mut specs = Vec::new();
    let mut seen = BTreeSet::new();

    for part in raw.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            return Err(syn::Error::new_spanned(
                lit,
                format!("empty term in `{attr_name}`"),
            ));
        }
        let words: Vec<&str> = trimmed.split_whitespace().collect();
        let mut path = Vec::new();
        for seg in words[0].split('.') {
            validate_ident(lit, seg)?;
            path.push(seg.to_owned());
        }
        let canonical = path.join(".");
        if !seen.insert(canonical.clone()) {
            return Err(syn::Error::new_spanned(
                lit,
                format!("duplicate field `{canonical}` in `{attr_name}`"),
            ));
        }

        let mut direction = DirectionSpec::Asc;
        let mut nulls = None;
        let mut idx = 1usize;

        if idx < words.len() {
            if words[idx].eq_ignore_ascii_case("asc") {
                direction = DirectionSpec::Asc;
                idx += 1;
            } else if words[idx].eq_ignore_ascii_case("desc") {
                direction = DirectionSpec::Desc;
                idx += 1;
            }
        }
        if idx < words.len() && words[idx].eq_ignore_ascii_case("nulls") {
            idx += 1;
            match words.get(idx).map(|s| s.to_ascii_lowercase()).as_deref() {
                Some("first") => nulls = Some(NullsSpec::First),
                Some("last") => nulls = Some(NullsSpec::Last),
                _ => {
                    return Err(syn::Error::new_spanned(
                        lit,
                        format!("expected `first` or `last` after `nulls` in `{attr_name}`"),
                    ));
                }
            }
            idx += 1;
        }
        if idx < words.len() {
            return Err(syn::Error::new_spanned(
                lit,
                format!("unexpected token `{}` in `{attr_name}`", words[idx]),
            ));
        }

        specs.push(ParsedSpec {
            path,
            direction,
            nulls,
        });
    }

    Ok(specs)
}

fn validate_specs(
    lit: &syn::LitStr,
    specs: &[ParsedSpec],
    exposed: &BTreeSet<String>,
    attr_name: &str,
) -> syn::Result<()> {
    for spec in specs {
        let root = &spec.path[0];
        if !exposed.contains(root) {
            return Err(syn::Error::new_spanned(
                lit,
                format!("`{attr_name}` references unknown or skipped field `{root}`"),
            ));
        }
    }
    Ok(())
}

fn validate_ident(lit: &syn::LitStr, seg: &str) -> syn::Result<()> {
    let mut chars = seg.chars();
    let Some(first) = chars.next() else {
        return Err(syn::Error::new_spanned(lit, "empty identifier"));
    };
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(syn::Error::new_spanned(
            lit,
            format!("invalid identifier `{seg}`"),
        ));
    }
    Ok(())
}

fn unwrap_option(ty: &Type) -> (&Type, bool) {
    if let Type::Path(path) = ty
        && let Some(segment) = path.path.segments.last()
        && segment.ident == "Option"
        && let PathArguments::AngleBracketed(args) = &segment.arguments
        && let Some(GenericArgument::Type(inner)) = args.args.first()
    {
        return (inner, true);
    }
    (ty, false)
}

fn is_serde_json_value(ty: &Type) -> bool {
    let Type::Path(path) = ty else {
        return false;
    };
    let segments: Vec<String> = path
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    segments == ["serde_json", "Value"] || segments == ["Value"]
}
