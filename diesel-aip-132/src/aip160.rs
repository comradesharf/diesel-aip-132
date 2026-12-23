//! Optional integration with `diesel-aip-160` ranking signals.
//!
//! Policy:
//! 1. If the user provides a non-empty `order_by` string, explicit user ordering
//!    always wins (with the model's `tie_breaker` appended if non-duplicate).
//! 2. If `order_by` is empty/whitespace and `compiled` contains the requested
//!    `fallback_signals` (e.g., `&["relevance"]`), those signals are used in
//!    priority order with their preferred direction, followed by `tie_breaker`.
//! 3. Otherwise, fall back to the model's `default_order` followed by `tie_breaker`.

use anyhow::Result;
use diesel::query_builder::QueryFragment;

use crate::{
    compiler::{Aip132Order, append_tie_breaker, compile_terms_with_defaults},
    diesel_helpers::Backend,
    ordering::Ordering,
    parser::{ParseOptions, parse_order_by_with_options},
};

/// Reconcile an AIP-132 `order_by` string with a `diesel-aip-160` [`CompiledQueryFilter`].
///
/// [`CompiledQueryFilter`]: diesel_aip_160::CompiledQueryFilter
pub fn compile_order_or_ranking<M>(
    order_by: &str,
    compiled: &mut diesel_aip_160::CompiledQueryFilter<M::Table>,
    fallback_signals: &[&str],
) -> Result<Option<Ordering<M::Table>>>
where
    M: Aip132Order,
    diesel_aip_160::Ordering<M::Table>: QueryFragment<Backend> + Send + 'static,
{
    compile_order_or_ranking_with_options::<M>(
        order_by,
        ParseOptions::default(),
        compiled,
        fallback_signals,
    )
}

/// Same as [`compile_order_or_ranking`], with explicit [`ParseOptions`].
pub fn compile_order_or_ranking_with_options<M>(
    order_by: &str,
    options: ParseOptions,
    compiled: &mut diesel_aip_160::CompiledQueryFilter<M::Table>,
    fallback_signals: &[&str],
) -> Result<Option<Ordering<M::Table>>>
where
    M: Aip132Order,
    diesel_aip_160::Ordering<M::Table>: QueryFragment<Backend> + Send + 'static,
{
    let parsed = parse_order_by_with_options(order_by, options)?;
    if !parsed.is_empty() {
        return compile_terms_with_defaults::<M>(&parsed);
    }

    if !fallback_signals.is_empty()
        && fallback_signals
            .iter()
            .all(|name| compiled.signals.iter().any(|s| s.name == *name))
    {
        let rank_ordering = compiled.ordering(fallback_signals)?;
        let mut ordering = Ordering::from_prebuilt(Box::new(rank_ordering));
        append_tie_breaker::<M>(&mut ordering)?;
        return Ok(ordering.into_option());
    }

    compile_terms_with_defaults::<M>(&[])
}
