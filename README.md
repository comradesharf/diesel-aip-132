# diesel-aip-132

Parse Google [AIP-132](https://google.aip.dev/132) `order_by` strings and compile
typed, allowlisted Diesel `ORDER BY` clauses. Complements
[`diesel-aip-160`](https://crates.io/crates/diesel-aip-160).

## Features

- Safe, bounded AIP-132 parser (`field [asc|desc]`, optional `nulls first|last` via `ParseOptions::allow_nulls`)
- `#[derive(Aip132Order)]` with `#[diesel(table_name = ...)]`, `#[aip132(skip)]`, `rename`, `adapter`, `jsonb`, `nulls_first`, `nulls_last`
- Struct-level `default_order` and `tie_breaker` validated at compile time (with automatic deduplication)
- Cross-backend JSONB path ordering (`#[derive(Aip132Jsonb)]` or `serde_json::Value`), parameterized on PostgreSQL (`#>>`), MySQL (`JSON_UNQUOTE(JSON_EXTRACT(...))`), and SQLite (`json_extract(...)`)
- Mutually exclusive backend features: `postgres`, `mysql`, `sqlite` (or no backend feature for parser-only mode)
- Native `NULLS FIRST` / `NULLS LAST` on PostgreSQL and SQLite; explicit error on MySQL
- Optional `diesel-aip-160` ranking signal integration (`aip-160`, `aip-160-sqlite`, `aip-160-mysql`, `aip-160-postgres`)

## Quick Start

```rust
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
    #[aip132(nulls_last)]
    priority: Option<i32>,
}

let order = Article::compile_order("priority desc")?.unwrap();
let query = articles::table.select(articles::id).order(order);
println!("{}", diesel::debug_query::<Backend, _>(&query));
```

## Verification

```sh
cargo test --workspace
cargo test -p diesel-aip-132 --features sqlite-integration
cargo test -p diesel-aip-132 --features postgres
cargo test -p diesel-aip-132 --features mysql
cargo test -p diesel-aip-132 --features "sqlite-integration,aip-160-sqlite"
```

## License

MIT
