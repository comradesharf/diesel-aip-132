# diesel-aip-132

Parse Google [AIP-132](https://google.aip.dev/132) `order_by` strings, validate
them against allowlisted model fields, and compile typed Diesel `ORDER BY`
clauses.

**Status: pre-1.0 (`0.1.0`).** Both crates share this version. <!-- x-release-please-version -->
The public API may change between minor releases prior to `1.0.0`.

`diesel-aip-132` re-exports `Aip132Order` and `Aip132Jsonb`; applications do not
need a separate derive dependency.

## Installation

Enable **exactly one** database backend (`sqlite`, `mysql`, or `postgres`), or
omit backend features for parser-only mode:

```toml
[dependencies]
diesel-aip-132 = { version = "=0.1.0", features = ["sqlite"] } # x-release-please-version
diesel = { version = "2", default-features = false, features = ["sqlite"] }
```

| Feature | Purpose |
| --- | --- |
| `default` (none) | Parser-only mode (`parse_order_by`, `OrderTerm`, limits) with no Diesel dependency |
| `postgres`, `mysql`, `sqlite` | Mutually exclusive backend selection |
| `postgres-integration`, `mysql-integration`, `sqlite-integration` | Backend plus driver for execution tests and live benchmarks |
| `aip-160` | Optional `diesel-aip-160` dependency for ranking reconciliation |
| `aip-160-sqlite`, `aip-160-mysql`, `aip-160-postgres` | Matching backend + `aip-160` ranking signal integration |

Enabling multiple backend features is a compile error. For `mysql` and
`postgres`, enable the matching feature on your app's `diesel` dependency when
connecting to a database.

## Quickstart

```rust
# #[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
# mod example {
# pub fn run() -> diesel_aip_132::anyhow::Result<()> {
use diesel::prelude::*;
use diesel_aip_132::{Aip132Order, Backend};

diesel::table! {
    articles (id) {
        id -> Integer,
        title -> Text,
        priority -> Nullable<Integer>,
    }
}

#[derive(Aip132Order)]
#[diesel(table_name = articles)]
#[aip132(default_order = "priority desc, title asc", tie_breaker = "id asc")]
struct Article {
    id: i32,
    title: String,
    #[cfg_attr(not(feature = "mysql"), aip132(nulls_last))]
    priority: Option<i32>,
}

if let Some(order) = Article::compile_order("priority desc")? {
    let query = articles::table.select(articles::id).order(order);
    println!("{}", diesel::debug_query::<Backend, _>(&query));
}
# Ok(())
# }
# }
# fn main() -> diesel_aip_132::anyhow::Result<()> {
# #[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
# example::run()?;
# Ok(())
# }
```

Equivalent PostgreSQL SQL (with `tie_breaker` appended automatically):

```sql
SELECT articles.id
FROM articles
ORDER BY articles.priority DESC NULLS LAST, articles.id ASC;
```

Empty or whitespace-only input falls back to `default_order` (plus
`tie_breaker`), or returns `Ok(None)` when neither is configured. Exclude
fields from ordering with `#[aip132(skip)]`.

## Spec conventions

- **Terms:** comma-separated field paths with optional case-insensitive `asc`/`desc` (default `asc`).
- **NULL placement:** optional case-insensitive `nulls first`/`nulls last` accepted only when `ParseOptions::allow_nulls` is enabled (native on PostgreSQL and SQLite; explicit error on MySQL).
- **Identifiers & paths:** strict ASCII `[A-Za-z_][A-Za-z0-9_]*` segments separated by `.` (max depth 8).
- **Duplicates & limits:** duplicate field paths are rejected; input is bounded by `MAX_ORDER_BYTES` (4,096), `MAX_ORDER_TERMS` (32), and `MAX_PATH_DEPTH` (8).
- **Defaults & tie-breakers:** struct-level `default_order` and `tie_breaker` are validated at compile time; `tie_breaker` terms already present in the user or default ordering are automatically deduplicated.

## Guides & reference

- [Syntax, NULL placement, and equivalent SQL](https://github.com/comradesharf/diesel-aip-132/blob/main/docs/syntax-and-sql.md)
- [JSONB ordering and custom adapters](https://github.com/comradesharf/diesel-aip-132/blob/main/docs/jsonb-and-adapters.md)
- [Integration with `diesel-aip-160` ranking](https://github.com/comradesharf/diesel-aip-132/blob/main/docs/aip160-ranking.md)
- [Compiler API, limits, testing, and benchmarks](https://github.com/comradesharf/diesel-aip-132/blob/main/docs/compiler-and-limits.md)
- [Runnable examples](https://docs.rs/crate/diesel-aip-132/latest/source/examples/) · [Companion `diesel-aip-160`](https://crates.io/crates/diesel-aip-160)
