# Integration with `diesel-aip-160` ranking

When pairing [`diesel-aip-160`](https://crates.io/crates/diesel-aip-160)
full-text search/ranking signals with `diesel-aip-132` ordering, enable the
matching backend feature:

| Backend | Feature flag |
| --- | --- |
| SQLite | `aip-160-sqlite` |
| MySQL | `aip-160-mysql` |
| PostgreSQL | `aip-160-postgres` |

The `aip-160` feature adds the optional `diesel-aip-160` dependency; each
`aip-160-<backend>` feature enables the corresponding backend on both crates.

## Precedence policy

`diesel_aip_132::aip160::compile_order_or_ranking` (and
`compile_order_or_ranking_with_options`) reconcile a caller's `order_by` string
with a `diesel_aip_160::CompiledQueryFilter<M::Table>`:

1. **Explicit user ordering wins:** if `order_by` is non-empty, compile it
   against `M` and append non-duplicate `M::tie_breaker()` terms.
2. **Ranking signal fallback:** if `order_by` is empty/whitespace and **every**
   name in `fallback_signals` is present in `compiled.signals`, compile those
   ranking signals via `compiled.ordering(fallback_signals)` in priority order
   with their preferred direction, then append non-duplicate `M::tie_breaker()`
   terms.
3. **Default ordering fallback:** otherwise, fall back to `M::default_order()`
   followed by non-duplicate `M::tie_breaker()` terms (or `Ok(None)` if neither
   is configured).

## Example

```rust
use diesel::prelude::*;
use diesel_aip_132::aip160::compile_order_or_ranking;
use diesel_aip_132::{Aip132Order, Backend};
use diesel_aip_160::Aip160Filter;

let mut compiled = Article::compile_query_filter("title:diesel")?;
let order = compile_order_or_ranking::<Article>(
    order_by,
    &mut compiled,
    &["relevance"],
)?;

let mut query = articles::table.into_boxed::<Backend>();
if let Some(predicate) = compiled.predicate {
    query = query.filter(predicate);
}
if let Some(order) = order {
    query = query.order(order);
}
let rows = query.load::<Article>(&mut conn)?;
```

- When `order_by` is `""` and `compiled` emitted a `"relevance"` signal, results
  are ordered by relevance followed by `Article::tie_breaker()`.
- When `order_by` is `"title asc"`, explicit title ordering overrides relevance
  (still followed by `tie_breaker`).
- When `order_by` is `""` and no `"relevance"` signal was emitted, results fall
  back to `Article::default_order()` plus `tie_breaker`.

See [`diesel-aip-132/tests/aip160_integration.rs`](../diesel-aip-132/tests/aip160_integration.rs)
for a complete working test suite.
