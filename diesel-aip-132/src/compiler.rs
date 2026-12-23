//! Trait and shared compilation logic for AIP-132 `order_by` compilation.

use anyhow::Result;
use diesel::Table;

use crate::{
    ordering::Ordering,
    parser::{OrderTerm, ParseOptions, parse_order_by_with_options},
};

/// Implemented by `#[derive(Aip132Order)]` for a Diesel model struct.
pub trait Aip132Order {
    /// The Diesel table associated with this model.
    type Table: Table;

    /// Compile a single validated [`OrderTerm`] against this model's field registry.
    fn compile_term(term: &OrderTerm) -> Result<Ordering<Self::Table>>;

    /// Optional model-level default ordering used when `order_by` is empty.
    fn default_order() -> Option<Vec<OrderTerm>> {
        None
    }

    /// Optional deterministic tie-breaker appended after user or default ordering.
    /// Terms whose canonical path is already present are skipped.
    fn tie_breaker() -> Option<Vec<OrderTerm>> {
        None
    }

    /// Parse and compile an AIP-132 `order_by` string using default [`ParseOptions`].
    fn compile_order(input: &str) -> Result<Option<Ordering<Self::Table>>> {
        Self::compile_order_with_options(input, ParseOptions::default())
    }

    /// Parse and compile an AIP-132 `order_by` string with explicit [`ParseOptions`].
    fn compile_order_with_options(
        input: &str,
        options: ParseOptions,
    ) -> Result<Option<Ordering<Self::Table>>> {
        let parsed = parse_order_by_with_options(input, options)?;
        compile_terms_with_defaults::<Self>(&parsed)
    }
}

/// Compile parsed user terms (or `M::default_order()` if empty) and append any
/// non-duplicate `M::tie_breaker()` terms.
pub fn compile_terms_with_defaults<M: Aip132Order + ?Sized>(
    terms: &[OrderTerm],
) -> Result<Option<Ordering<M::Table>>> {
    let mut ordering = Ordering::empty();

    if !terms.is_empty() {
        for term in terms {
            let compiled = M::compile_term(term)?.with_path(term.canonical_path());
            ordering.then_append(compiled);
        }
    } else if let Some(defaults) = M::default_order() {
        for term in &defaults {
            let compiled = M::compile_term(term)?.with_path(term.canonical_path());
            ordering.then_append(compiled);
        }
    }

    append_tie_breaker::<M>(&mut ordering)?;
    Ok(ordering.into_option())
}

/// Append `M::tie_breaker()` terms whose canonical paths are not already in `ordering`.
pub fn append_tie_breaker<M: Aip132Order + ?Sized>(
    ordering: &mut Ordering<M::Table>,
) -> Result<()> {
    if let Some(tie_breakers) = M::tie_breaker() {
        for term in &tie_breakers {
            let canonical = term.canonical_path();
            if !ordering.has_path(&canonical) {
                let compiled = M::compile_term(term)?.with_path(canonical);
                ordering.then_append(compiled);
            }
        }
    }
    Ok(())
}
