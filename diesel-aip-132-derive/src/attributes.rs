//! Shared proc-macro attribute parsing helpers.

use syn::{Attribute, Data, DeriveInput, Fields, FieldsNamed, Meta};

pub(super) fn named_fields<'a>(
    input: &'a DeriveInput,
    derive_name: &str,
) -> syn::Result<&'a FieldsNamed> {
    match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => Ok(fields),
            _ => Err(syn::Error::new_spanned(
                &input.ident,
                format!("{derive_name} requires a struct with named fields"),
            )),
        },
        _ => Err(syn::Error::new_spanned(
            &input.ident,
            format!("{derive_name} can only be derived for structs"),
        )),
    }
}

pub(super) fn diesel_table_name(input: &DeriveInput) -> syn::Result<syn::Path> {
    let mut table = None;
    for attr in &input.attrs {
        if !attr.path().is_ident("diesel") {
            continue;
        }
        let nested = attr.parse_args_with(
            syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated,
        )?;
        for meta in nested {
            if meta.path().is_ident("table_name") {
                let Meta::NameValue(nv) = meta else {
                    return Err(syn::Error::new_spanned(
                        meta,
                        "expected `table_name = path::to::table`",
                    ));
                };
                if table.is_some() {
                    return Err(syn::Error::new_spanned(nv, "duplicate `table_name`"));
                }
                let value = nv.value;
                table = Some(syn::parse2::<syn::Path>(quote::quote!(#value))?);
            }
        }
    }
    table.ok_or_else(|| {
        syn::Error::new_spanned(
            &input.ident,
            "Aip132Order requires #[diesel(table_name = ...)]",
        )
    })
}

pub(super) fn extract_rename(attrs: &[Attribute]) -> syn::Result<Option<String>> {
    let mut rename = None;
    for attr in attrs {
        if attr.path().is_ident("aip132") || attr.path().is_ident("serde") {
            let is_aip132 = attr.path().is_ident("aip132");
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("rename") {
                    let lit: syn::LitStr = meta.value()?.parse()?;
                    if rename.is_some() {
                        return Err(meta.error("duplicate `rename` attribute"));
                    }
                    rename = Some(lit.value());
                    Ok(())
                } else if is_aip132 {
                    Err(meta.error("expected `rename = \"...\"`"))
                } else {
                    // Ignore unrelated serde attributes (e.g. default, skip_serializing_if).
                    if meta.input.peek(syn::Token![=]) {
                        let _ = meta.value()?.parse::<syn::Expr>()?;
                    } else if meta.input.peek(syn::token::Paren) {
                        let content;
                        syn::parenthesized!(content in meta.input);
                        let _ = content.parse::<proc_macro2::TokenStream>()?;
                    }
                    Ok(())
                }
            })?;
        }
    }
    Ok(rename)
}
