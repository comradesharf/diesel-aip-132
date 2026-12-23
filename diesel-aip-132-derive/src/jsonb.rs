//! `#[derive(Aip132Jsonb)]` codegen.

use quote::quote;
use syn::DeriveInput;

use crate::attributes::{extract_rename, named_fields};

pub(super) fn expand(input: DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let fields = named_fields(&input, "Aip132Jsonb")?;
    let mut arms = Vec::new();
    for field in &fields.named {
        let ident = field.ident.as_ref().unwrap();
        let rust_name = ident.to_string();
        let stored_key = extract_rename(&field.attrs)?.unwrap_or_else(|| rust_name.clone());
        arms.push(quote!(#rust_name => ::core::option::Option::Some(#stored_key),));
    }

    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    Ok(quote! {
        impl #impl_generics ::diesel_aip_132::JsonbPath for #name #ty_generics #where_clause {
            fn stored_key(field: &str) -> ::core::option::Option<&str> {
                match field {
                    #(#arms)*
                    _ => ::core::option::Option::None,
                }
            }
        }
    })
}
