# Releasing diesel-aip-132

Releases are automated with [Release Please](https://github.com/googleapis/release-please)
and [crates.io Trusted Publishing](https://crates.io/docs/trusted-publishing)
via [.github/workflows/release-please.yml](.github/workflows/release-please.yml).
Both workspace crates release together in lockstep under a single `vX.Y.Z` tag.

## How releases work

1. Merge conventional commits to `main`:
   - `fix:` bumps patch (`0.1.0` → `0.1.1`)
   - `feat:` bumps minor (`0.1.0` → `0.2.0`)
   - `feat!:` or `BREAKING CHANGE:` bumps minor while pre-1.0 (`bump-minor-pre-major: true`)
   - To request a specific version (such as `1.0.0`), include a `Release-As: X.Y.Z` footer in a commit message.
2. Release Please opens and maintains a release PR that updates:
   - `[workspace.package].version` in `Cargo.toml`
   - `diesel-aip-132-derive` dependency version in `diesel-aip-132/Cargo.toml`
   - `CHANGELOG.md`
   - Marked version pins in `diesel-aip-132/README.md` and `diesel-aip-132-derive/README.md`
3. When the release PR is merged, Release Please creates the `vX.Y.Z` tag and GitHub Release, then the `publish` job publishes `diesel-aip-132-derive`, waits for crates.io index availability, and publishes `diesel-aip-132`.

## One-time repository setup

- On **crates.io**, enable Trusted Publishing for both `diesel-aip-132-derive` and `diesel-aip-132` referencing:
  - Repository owner: `comradesharf`
  - Repository name: `diesel-aip-132`
  - Workflow filename: `release-please.yml`
- On **GitHub**, enable *Allow GitHub Actions to create and approve pull requests* under Repository Settings → Actions → General.

## Validate before merging a release PR

Run backend configurations separately because enabling multiple backends is unsupported.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo test --workspace --locked --all-targets --features sqlite-integration,aip-160-sqlite
cargo test --workspace --locked --all-targets --features mysql
cargo test --workspace --locked --all-targets --features postgres
cargo test --workspace --locked --doc --features postgres
cargo test --workspace --locked --doc --features mysql
cargo test --workspace --locked --doc --features sqlite-integration,aip-160-sqlite
for backend in sqlite-integration,aip-160-sqlite mysql postgres; do
  cargo clippy --workspace --locked --all-targets --features "$backend" -- -D warnings
  RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps --features "$backend"
done
./scripts/test-integration.sh
```

The final command requires Docker and executes the database integration tests.

## Manual publish fallback

If the automated publish job needs to be completed manually, publish the derive crate first so the runtime crate's versioned dependency can resolve on crates.io:

```sh
cargo publish -p diesel-aip-132-derive --locked --dry-run
cargo publish -p diesel-aip-132-derive --locked
cargo publish -p diesel-aip-132 --locked --dry-run
cargo publish -p diesel-aip-132 --locked
```
