# JSONB ordering and custom adapters

`diesel-aip-132` supports parameterized cross-backend JSON/JSONB path ordering
and application-owned `OrderAdapter` implementations for custom SQL expressions.

## JSONB ordering with `#[derive(Aip132Jsonb)]`

Annotate a JSON/JSONB model column with `#[aip132(jsonb)]` and derive
`Aip132Jsonb` on the column's Rust type to allowlist the **first** path segment:

```rust
use diesel_aip_132::{Aip132Jsonb, Aip132Order};

#[derive(Aip132Jsonb)]
struct Meta {
    #[serde(rename = "scoreKey")]
    score: String,
    #[aip132(rename = "updated_at")]
    updated: String,
}

#[derive(Aip132Order)]
#[diesel(table_name = articles)]
struct Article {
    id: i32,
    #[aip132(jsonb)]
    meta: Meta,
    raw_meta: serde_json::Value,
}
```

- `#[derive(Aip132Jsonb)]` supports both `#[aip132(rename = "...")]` and
  `#[serde(rename = "...")]` on struct fields. Unrelated `#[serde(...)]`
  attributes (such as `default` or `skip_serializing_if`) are ignored.
- Unknown first segments on a derived struct are rejected at runtime with an
  error (`unknown JSONB field ...`).
- Later segments in a dotted path (for example `meta.score.nested`) are passed
  through directly as stored JSON keys.
- `serde_json::Value` (and `Option<serde_json::Value>`) automatically implements
  `JsonbPath` by accepting arbitrary first keys, and `#[derive(Aip132Order)]`
  auto-detects it without requiring `#[aip132(jsonb)]`.
- Ordering directly on a root JSONB column without a sub-path (for example
  `order_by = "meta"`) is rejected unless handled by a custom `OrderAdapter`.

### Parameterized backend SQL

Path segments are always bound as SQL parameters, never interpolated:

- **PostgreSQL:** `column #>> $1` with `Array<Text>` bind (e.g. `["scoreKey", "nested"]`).
- **MySQL:** `JSON_UNQUOTE(JSON_EXTRACT(column, ?))` with `Text` JSON path bind (e.g. `$.scoreKey.nested`).
- **SQLite:** `json_extract(column, ?)` with `Text` JSON path bind (e.g. `$.scoreKey.nested`).

On MySQL and SQLite, non-identifier segments containing special characters are
quoted as `."..."` with `"` and `\` escaped.

## Custom `OrderAdapter`

Use `#[aip132(adapter = MyAdapter)]` when a field needs a custom SQL expression,
case-insensitive collation, cast, computed ranking, or custom JSONB handling:

```rust
use diesel::prelude::*;
use diesel_aip_132::{Direction, NullsOrder, OrderAdapter, Ordering};

struct LowerNameOrder;

impl OrderAdapter<items::name> for LowerNameOrder {
    fn order_expression(
        column: items::name,
        path: &[String],
        direction: Direction,
        nulls: Option<NullsOrder>,
    ) -> diesel_aip_132::anyhow::Result<Ordering<items::table>> {
        diesel_aip_132::anyhow::ensure!(
            path.is_empty(),
            "field `title` does not support nested paths"
        );
        diesel::define_sql_function!(
            fn lower(x: diesel::sql_types::Text) -> diesel::sql_types::Text
        );
        Ordering::from_expression(lower(column), direction, nulls)
    }
}

#[derive(Aip132Order)]
#[diesel(table_name = items)]
struct Item {
    id: i32,
    #[aip132(rename = "title", adapter = LowerNameOrder)]
    name: String,
}
```

### Safety guidelines

- Always validate `path` (reject unexpected sub-paths if the adapter does not
  handle them).
- Bind all dynamic values as Diesel parameters; SQL structure must come from
  trusted application code.
- `#[aip132(adapter = ...)]` cannot be combined with `#[aip132(jsonb)]` or
  `#[aip132(skip)]`.
