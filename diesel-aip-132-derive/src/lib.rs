//! Derive macros for AIP-132 `order_by` sorting with Diesel.

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

mod attributes;
mod jsonb;
mod order;

/// Derive `diesel_aip_132::Aip132Order` for a named-field Diesel model struct.
///
/// Requires `#[diesel(table_name = path::to::table)]`.
#[proc_macro_derive(Aip132Order, attributes(diesel, aip132))]
pub fn derive_aip132_order(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    order::expand(input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Derive `diesel_aip_132::JsonbPath` for a named-field JSONB struct.
#[proc_macro_derive(Aip132Jsonb, attributes(aip132, serde))]
pub fn derive_aip132_jsonb(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    jsonb::expand(input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
