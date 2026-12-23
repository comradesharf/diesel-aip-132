#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

echo "=== Compile-only benchmarks ==="
for backend in sqlite mysql postgres; do
    cargo bench -p diesel-aip-132 --locked --bench order_compile --features "$backend"
done

echo ""
echo "=== Live execution benchmarks ==="
cargo bench -p diesel-aip-132 --locked --bench order_exec --features sqlite-integration

if [ -n "${AIP132_TEST_DATABASE_URL:-}" ]; then
    cargo bench -p diesel-aip-132 --locked --bench order_exec --features postgres-integration
else
    echo "skipping postgres order_exec benchmark: AIP132_TEST_DATABASE_URL is not set"
fi

if [ -n "${AIP132_MYSQL_DATABASE_URL:-}" ]; then
    cargo bench -p diesel-aip-132 --locked --bench order_exec --features mysql-integration
else
    echo "skipping mysql order_exec benchmark: AIP132_MYSQL_DATABASE_URL is not set"
fi
