# diesel-aip-132

Parse Google [AIP-132](https://google.aip.dev/132) `order_by` strings and compile
typed, allowlisted Diesel `ORDER BY` clauses.

Enable **exactly one** of the `postgres`, `mysql`, or `sqlite` features (or none
for parser-only usage). See the workspace README for full examples and
verification commands.
