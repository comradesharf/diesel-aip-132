# diesel-aip-132 workspace

Parse Google [AIP-132](https://google.aip.dev/132) `order_by` strings and compile
typed, allowlisted Diesel `ORDER BY` clauses. Supports PostgreSQL, MySQL, and
SQLite, plus a parser-only mode with no backend feature enabled. Complements
[`diesel-aip-160`](https://crates.io/crates/diesel-aip-160).

The project is pre-1.0 (`0.1.0`); breaking changes between minor versions are
expected.

## Crates & links

- [`diesel-aip-132`](diesel-aip-132/README.md) — runtime parser, compiler, JSONB extraction, `OrderAdapter`, and optional `diesel-aip-160` ranking integration ([docs.rs](https://docs.rs/diesel-aip-132))
- [`diesel-aip-132-derive`](diesel-aip-132-derive/README.md) — `Aip132Order` and `Aip132Jsonb` derive macros
- [Release process](RELEASE.md) · [Companion `diesel-aip-160`](https://crates.io/crates/diesel-aip-160)

## Spec conventions

- **Terms:** comma-separated field paths with optional case-insensitive `asc`/`desc` (default `asc`).
- **NULL placement:** optional case-insensitive `nulls first`/`nulls last` accepted only when `ParseOptions::allow_nulls` is enabled (native on PostgreSQL and SQLite; explicit error on MySQL).
- **Identifiers & paths:** strict ASCII `[A-Za-z_][A-Za-z0-9_]*` segments separated by `.` (max depth 8).
- **Duplicates & limits:** duplicate field paths are rejected; input is bounded by `MAX_ORDER_BYTES` (4,096), `MAX_ORDER_TERMS` (32), and `MAX_PATH_DEPTH` (8).
- **Defaults & tie-breakers:** struct-level `default_order` and `tie_breaker` are validated at compile time; `tie_breaker` terms already present in the user or default ordering are automatically deduplicated.
- **JSONB ordering:** `#[derive(Aip132Jsonb)]` allowlists the first path segment (with optional `#[aip132(rename = "...")]` or `#[serde(rename = "...")]`); `serde_json::Value` permits arbitrary keys. All path values are bound as SQL parameters.

## Guides

- [Syntax, NULL placement, and equivalent SQL](docs/syntax-and-sql.md)
- [JSONB ordering and custom adapters](docs/jsonb-and-adapters.md)
- [Integration with `diesel-aip-160` ranking](docs/aip160-ranking.md)
- [Compiler API, limits, testing, and benchmarks](docs/compiler-and-limits.md)

## Documentation (docs-as-code)

- Markdown guides live in `docs/` alongside the code and are updated in the same PR as behavior changes.
- `diesel-aip-132/README.md` is embedded directly into rustdoc and its Rust example runs as a doctest.
- Runnable examples live under `diesel-aip-132/examples/`, tests under `diesel-aip-132/tests/`, and benchmarks under `diesel-aip-132/benches/`.
- Agent usage instructions live in [`.agents/skills/diesel-aip-132/SKILL.md`](.agents/skills/diesel-aip-132/SKILL.md).

## Quick checks & benchmarks

Backend features are mutually exclusive; run each backend configuration separately:

```sh
cargo test --workspace --locked
cargo test --workspace --locked --all-targets --features sqlite-integration,aip-160-sqlite
cargo test --workspace --locked --all-targets --features mysql
cargo test --workspace --locked --all-targets --features postgres
cargo test --workspace --locked --doc --features postgres
cargo doc -p diesel-aip-132 --no-deps --features postgres
```

Use `./scripts/test-integration.sh` for the Docker Compose database integration
suite and `./scripts/bench.sh` for the compile-only and live database benchmarks.
The Rust toolchain is pinned in `rust-toolchain.toml`.

## License

MIT
