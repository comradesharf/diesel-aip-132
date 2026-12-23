# diesel-aip-132-derive

Derive macros for compiling Google [AIP-132](https://google.aip.dev/132)
`order_by` strings against Diesel models.

**Status: pre-1.0 (`0.2.0`).** Prefer the macros re-exported by <!-- x-release-please-version -->
[`diesel-aip-132`](../diesel-aip-132), which provides the parser, compiler,
JSONB extraction, and runtime helpers used by generated code.

## Derived macros

| Macro | Purpose |
| --- | --- |
| `Aip132Order` | Implements `diesel_aip_132::Aip132Order` and adds inherent `Model::compile_order(&str)` and `Model::compile_order_with_options(&str, ParseOptions)` methods. |
| `Aip132Jsonb` | Implements `diesel_aip_132::JsonbPath` to map Rust struct field names (with optional `#[aip132(rename = "...")]` or `#[serde(rename = "...")]`) to stored JSON keys. |

## Example

```rust
use diesel_aip_132::{Aip132Jsonb, Aip132Order};

#[derive(Aip132Jsonb)]
struct Meta {
    #[serde(rename = "scoreKey")]
    score: String,
}

#[derive(Aip132Order)]
#[diesel(table_name = articles)]
#[aip132(default_order = "priority desc, title asc", tie_breaker = "id asc")]
struct Article {
    id: i32,
    #[aip132(rename = "title")]
    headline: String,
    #[aip132(nulls_last)]
    priority: Option<i32>,
    #[aip132(jsonb)]
    meta: Meta,
    #[aip132(skip)]
    internal_note: String,
}
```

## Supported `#[aip132(...)]` attributes

### Struct-level (`Aip132Order`)

- `#[aip132(default_order = "field [asc|desc] [nulls first|last], ...")]` — default ordering applied when input is empty or whitespace-only.
- `#[aip132(tie_breaker = "field [asc|desc] [nulls first|last], ...")]` — deterministic tie-breaker appended after user or default ordering (deduplicated by canonical path).

### Field-level (`Aip132Order`)

- `#[aip132(skip)]` — exclude a field from ordering.
- `#[aip132(rename = "exposed_name")]` — expose the column under a different API field name (validated as an ASCII identifier).
- `#[aip132(adapter = path::Adapter)]` — custom `OrderAdapter<Column>` for expressions, casts, or custom SQL functions.
- `#[aip132(jsonb)]` — treat the column as a JSON/JSONB object using the field type's `JsonbPath` implementation (automatic for `serde_json::Value` and `Option<serde_json::Value>`).
- `#[aip132(nulls_first)]` / `#[aip132(nulls_last)]` / `#[aip132(nulls = "first"|"last")]` — default NULL placement when the caller does not specify one.

### Field-level (`Aip132Jsonb`)

- `#[aip132(rename = "stored_key")]` or `#[serde(rename = "stored_key")]` — map a Rust field name to its stored JSON key. Unrelated `#[serde(...)]` attributes are ignored.

## Validation notes

- Both derives require a struct with named fields.
- `Aip132Order` requires `#[diesel(table_name = ...)]`.
- `#[aip132(skip)]` cannot be combined with any other `aip132` field attribute.
- `#[aip132(adapter = ...)]` cannot be combined with `#[aip132(jsonb)]`.
- Duplicate exposed field names and `default_order`/`tie_breaker` references to unknown or skipped fields fail at compile time.

## Guides & development

- [Syntax, NULL placement, and equivalent SQL](https://github.com/comradesharf/diesel-aip-132/blob/main/docs/syntax-and-sql.md)
- [JSONB ordering and custom adapters](https://github.com/comradesharf/diesel-aip-132/blob/main/docs/jsonb-and-adapters.md)
- [Integration with `diesel-aip-160` ranking](https://github.com/comradesharf/diesel-aip-132/blob/main/docs/aip160-ranking.md)

```sh
cargo test -p diesel-aip-132-derive
```
