# Syntax, NULL placement, and equivalent SQL

`diesel-aip-132` implements a strict, bounded parser for Google
[AIP-132](https://google.aip.dev/132) `order_by` query strings in
`diesel_aip_132::parser`.

## Grammar

```text
order_by  := "" | term ("," term)*
term      := path [direction] [nulls]
path      := ident ("." ident)*
ident     := [A-Za-z_][A-Za-z0-9_]*
direction := "asc" | "desc"                (case-insensitive, default: asc)
nulls     := "nulls" ("first" | "last")    (case-insensitive, opt-in)
```

Whitespace around commas and between tokens is ignored. Empty segments (such as
`"title, "` or `", title"`), double dots (`"meta..score"`), leading/trailing
dots, and duplicate canonical field paths (such as `"title asc, title desc"`)
are rejected with byte-offset error messages.

### Empty input

`parse_order_by("")` and `parse_order_by("   ")` return `Ok(Vec::new())`.
When compiled via `Model::compile_order`:

1. If `#[aip132(default_order = "...")]` is configured, it is used.
2. Any `#[aip132(tie_breaker = "...")]` terms whose canonical path is not
   already present are appended.
3. If neither is configured, `compile_order` returns `Ok(None)`.

## `NULLS FIRST` / `NULLS LAST`

By default, user-supplied `nulls first` / `nulls last` modifiers are **rejected**
to preserve strict AIP-132 behavior. Opt in per call with `ParseOptions`:

```rust
use diesel_aip_132::{Aip132Order, ParseOptions};

let opts = ParseOptions { allow_nulls: true };
let order = Article::compile_order_with_options("priority desc nulls last", opts)?;
```

Field-level defaults (`#[aip132(nulls_first)]`, `#[aip132(nulls_last)]`, or
`#[aip132(nulls = "first"|"last")]`) are applied when the caller does not
specify an explicit `NULLS` modifier. An explicit caller modifier overrides the
field default.

> **MySQL:** MySQL does not support native `NULLS FIRST` / `NULLS LAST` syntax.
> `diesel-aip-132` returns an explicit error both from `Ordering::from_expression`
> and during `QueryFragment::walk_ast` when any `NullsOrder` is requested under
> the `mysql` feature.

## Equivalent SQL across backends

| `order_by` input | PostgreSQL | MySQL | SQLite |
| --- | --- | --- | --- |
| `title` | `table.title ASC` | `` `table`.`title` ASC `` | `` `table`.`title` ASC `` |
| `title desc` | `table.title DESC` | `` `table`.`title` DESC `` | `` `table`.`title` DESC `` |
| `priority desc nulls last` | `table.priority DESC NULLS LAST` | **Error** (unsupported) | `` `table`.`priority` DESC NULLS LAST `` |
| `meta.score desc` | `table.meta #>> $1 DESC` (`["scoreKey"]`) | `` JSON_UNQUOTE(JSON_EXTRACT(`table`.`meta`, ?)) DESC `` (`"$.scoreKey"`) | `` json_extract(`table`.`meta`, ?) DESC `` (`"$.scoreKey"`) |
| `raw_meta.author.name asc` | `table.raw_meta #>> $1 ASC` (`["author", "name"]`) | `` JSON_UNQUOTE(JSON_EXTRACT(`table`.`raw_meta`, ?)) ASC `` (`"$.author.name"`) | `` json_extract(`table`.`raw_meta`, ?) ASC `` (`"$.author.name"`) |

## Tie-breaker deduplication

If a model specifies `#[aip132(tie_breaker = "id asc")]`:

- `order_by = "priority desc"` compiles to `priority DESC, id ASC`.
- `order_by = "priority desc, id desc"` compiles to `priority DESC, id DESC` — the
  caller's `id desc` is preserved and `tie_breaker`'s `id asc` is skipped.
- `order_by = ""` with `default_order = "priority desc, title asc"` compiles to
  `priority DESC, title ASC, id ASC`.
