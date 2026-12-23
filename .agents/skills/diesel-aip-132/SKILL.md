---
name: diesel-aip-132
description: >-
  Use when integrating or querying with the diesel-aip-132 crate (parsing
  AIP-132 order_by strings into typed, allowlisted Diesel ORDER BY clauses,
  JSONB path ordering, OrderAdapter, or diesel-aip-160 ranking reconciliation).
---

# diesel-aip-132

- **Install with one backend (or none):** Add `diesel-aip-132` (re-exports `Aip132Order`, `Aip132Jsonb`) and enable **exactly one** of `postgres`, `mysql`, or `sqlite`—or leave default features empty for parser-only mode. Enabling multiple backends is a compile error. For `diesel-aip-160` ranking integration, enable the matching `aip-160-sqlite`, `aip-160-mysql`, or `aip-160-postgres` feature.
- **Derive and compile:** Annotate a named-field struct with `#[derive(Aip132Order)]` and `#[diesel(table_name = your_table)]`, optionally adding `#[aip132(default_order = "...", tie_breaker = "...")]`. Call `Model::compile_order(input)?` (or `Model::compile_order_with_options(input, ParseOptions { allow_nulls: true })?`). Pass `Some(ordering)` directly to `.order(ordering)` on a Diesel query.
- **Syntax & backend gotchas:** Accepts comma-separated dotted paths (`[A-Za-z_][A-Za-z0-9_]*`) with optional case-insensitive `asc`/`desc` (default `asc`). `nulls first`/`nulls last` in user input requires `ParseOptions::allow_nulls = true`. **MySQL rejects native `NULLS FIRST`/`NULLS LAST`** with an explicit error (even from field-level `#[aip132(nulls_first|nulls_last)]`). Duplicate field paths are rejected. Empty input falls back to `default_order` (+ `tie_breaker`), or returns `Ok(None)` if neither is set. `tie_breaker` terms whose canonical path is already present are automatically skipped.
- **Limits:** `MAX_ORDER_BYTES` (4,096), `MAX_ORDER_TERMS` (32), `MAX_PATH_DEPTH` (8).
- **Attributes, JSONB & adapters:** Use `#[aip132(skip)]` (cannot combine with other field attrs), `rename = "..."`, `nulls_first`/`nulls_last`/`nulls = "first"|"last"`, `jsonb` (or `serde_json::Value` automatically), and `adapter = MyAdapter` (implementing `OrderAdapter<Column>`, cannot combine with `jsonb`). Derive `Aip132Jsonb` on a struct to allowlist its first JSONB key (supports `#[aip132(rename = "...")]` and `#[serde(rename = "...")]`); `serde_json::Value` allows arbitrary keys. Bare root JSONB ordering without a sub-path is rejected unless handled by a custom adapter.
- **AIP-160 ranking:** Use `diesel_aip_132::aip160::compile_order_or_ranking::<Model>(order_by, &mut compiled, &["relevance"])?` (or `_with_options`). Policy: non-empty user `order_by` always wins (+ `tie_breaker`); otherwise if all `fallback_signals` exist in `compiled.signals`, use ranking ordering (+ `tie_breaker`); otherwise fall back to `default_order` (+ `tie_breaker`).
- **Deep dives & verification:** See `docs/syntax-and-sql.md`, `docs/jsonb-and-adapters.md`, `docs/aip160-ranking.md`, and `docs/compiler-and-limits.md`. Run backend tests separately (e.g., `cargo test --workspace --locked --all-targets --features sqlite-integration,aip-160-sqlite`) and benchmarks via `./scripts/bench.sh`.
