#[cfg(any(
    feature = "sqlite-integration",
    feature = "mysql-integration",
    feature = "postgres-integration"
))]
mod bench_impl {
    use std::hint::black_box;
    use std::time::Instant;

    use diesel::prelude::*;
    use diesel_aip_132::{
        Aip132Jsonb, Aip132Order, Direction, NullsOrder, OrderAdapter, Ordering, ParseOptions,
        diesel,
    };

    const ROW_COUNT: usize = 1_000;

    #[cfg(feature = "postgres-integration")]
    diesel::table! {
        aip132_bench_items (id) {
            id -> Integer,
            name -> Text,
            label -> Text,
            priority -> Nullable<Integer>,
            meta -> Jsonb,
            raw_meta -> Jsonb,
        }
    }

    #[cfg(feature = "mysql-integration")]
    diesel::table! {
        aip132_bench_items (id) {
            id -> Integer,
            name -> Text,
            label -> Text,
            priority -> Nullable<Integer>,
            meta -> Json,
            raw_meta -> Json,
        }
    }

    #[cfg(feature = "sqlite-integration")]
    diesel::table! {
        aip132_bench_items (id) {
            id -> Integer,
            name -> Text,
            label -> Text,
            priority -> Nullable<Integer>,
            meta -> Text,
            raw_meta -> Text,
        }
    }

    #[allow(dead_code)]
    #[derive(Aip132Jsonb)]
    struct Meta {
        #[serde(rename = "scoreKey")]
        score: String,
    }

    struct LowerLabelOrder;
    impl OrderAdapter<aip132_bench_items::label> for LowerLabelOrder {
        fn order_expression(
            column: aip132_bench_items::label,
            path: &[String],
            direction: Direction,
            nulls: Option<NullsOrder>,
        ) -> diesel_aip_132::anyhow::Result<Ordering<aip132_bench_items::table>> {
            diesel_aip_132::anyhow::ensure!(path.is_empty(), "unexpected sub-path");
            diesel::define_sql_function!(fn lower(x: diesel::sql_types::Text) -> diesel::sql_types::Text);
            Ordering::from_expression(lower(column), direction, nulls)
        }
    }

    #[allow(dead_code)]
    #[derive(Aip132Order)]
    #[diesel(table_name = aip132_bench_items)]
    #[aip132(default_order = "priority desc, title asc", tie_breaker = "id asc")]
    struct Item {
        id: i32,
        #[aip132(rename = "title")]
        name: String,
        #[aip132(rename = "lower_title", adapter = LowerLabelOrder)]
        label: String,
        #[cfg_attr(not(feature = "mysql-integration"), aip132(nulls_last))]
        priority: Option<i32>,
        #[aip132(jsonb)]
        meta: Meta,
        raw_meta: serde_json::Value,
    }

    fn backend_name() -> &'static str {
        #[cfg(feature = "postgres-integration")]
        return "postgres";
        #[cfg(feature = "mysql-integration")]
        return "mysql";
        #[cfg(feature = "sqlite-integration")]
        return "sqlite";
    }

    fn bench<F, R>(name: &str, warmup: usize, iterations: usize, samples: usize, mut f: F)
    where
        F: FnMut() -> R,
    {
        for _ in 0..warmup {
            black_box(f());
        }
        let mut times_ns = Vec::with_capacity(samples);
        for _ in 0..samples {
            let start = Instant::now();
            for _ in 0..iterations {
                black_box(f());
            }
            let elapsed = start.elapsed().as_nanos() as f64 / iterations as f64;
            times_ns.push(elapsed);
        }
        times_ns.sort_by(|a, b| a.total_cmp(b));
        let median_ms = times_ns[samples / 2] / 1_000_000.0;
        let p95_ms = times_ns[(samples * 95) / 100] / 1_000_000.0;
        let ops_per_sec = 1_000_000_000.0 / times_ns[samples / 2];
        println!(
            "{name:<32} median={median_ms:>7.3} ms/op  p95={p95_ms:>7.3} ms/op  ({ops_per_sec:>8.1} ops/s)"
        );
    }

    #[cfg(feature = "sqlite-integration")]
    fn setup_conn() -> Option<diesel::sqlite::SqliteConnection> {
        let mut conn = diesel::sqlite::SqliteConnection::establish(":memory:").unwrap();
        diesel::sql_query(
            "CREATE TABLE aip132_bench_items (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                label TEXT NOT NULL,
                priority INTEGER NULL,
                meta TEXT NOT NULL,
                raw_meta TEXT NOT NULL
            )",
        )
        .execute(&mut conn)
        .unwrap();
        for i in 1..=ROW_COUNT {
            let id = i as i32;
            let name = format!("item-{:04}", (i * 7919) % ROW_COUNT);
            let label = name.clone();
            let priority = if i % 5 == 0 {
                None
            } else {
                Some(((i * 31) % 100) as i32)
            };
            let meta = format!(r#"{{"scoreKey":"{:03}"}}"#, (i * 17) % 1000);
            let raw_meta = format!(r#"{{"group":{{"rank":"{:03}"}}}}"#, (i * 29) % 1000);
            diesel::insert_into(aip132_bench_items::table)
                .values((
                    aip132_bench_items::id.eq(id),
                    aip132_bench_items::name.eq(name),
                    aip132_bench_items::label.eq(label),
                    aip132_bench_items::priority.eq(priority),
                    aip132_bench_items::meta.eq(meta),
                    aip132_bench_items::raw_meta.eq(raw_meta),
                ))
                .execute(&mut conn)
                .unwrap();
        }
        Some(conn)
    }

    #[cfg(feature = "postgres-integration")]
    fn setup_conn() -> Option<diesel::pg::PgConnection> {
        let Ok(url) = std::env::var("AIP132_TEST_DATABASE_URL") else {
            eprintln!(
                "skipping postgres order_exec benchmark: AIP132_TEST_DATABASE_URL is not set"
            );
            return None;
        };
        let mut conn = diesel::pg::PgConnection::establish(&url).expect("connect to postgres");
        conn.begin_test_transaction().unwrap();
        diesel::sql_query(
            "CREATE TEMP TABLE aip132_bench_items (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                label TEXT NOT NULL,
                priority INTEGER NULL,
                meta JSONB NOT NULL,
                raw_meta JSONB NOT NULL
            )",
        )
        .execute(&mut conn)
        .unwrap();
        for i in 1..=ROW_COUNT {
            let id = i as i32;
            let name = format!("item-{:04}", (i * 7919) % ROW_COUNT);
            let label = name.clone();
            let priority = if i % 5 == 0 {
                None
            } else {
                Some(((i * 31) % 100) as i32)
            };
            let meta = serde_json::json!({ "scoreKey": format!("{:03}", (i * 17) % 1000) });
            let raw_meta =
                serde_json::json!({ "group": { "rank": format!("{:03}", (i * 29) % 1000) } });
            diesel::insert_into(aip132_bench_items::table)
                .values((
                    aip132_bench_items::id.eq(id),
                    aip132_bench_items::name.eq(name),
                    aip132_bench_items::label.eq(label),
                    aip132_bench_items::priority.eq(priority),
                    aip132_bench_items::meta.eq(meta),
                    aip132_bench_items::raw_meta.eq(raw_meta),
                ))
                .execute(&mut conn)
                .unwrap();
        }
        Some(conn)
    }

    #[cfg(feature = "mysql-integration")]
    fn setup_conn() -> Option<diesel::mysql::MysqlConnection> {
        let Ok(url) = std::env::var("AIP132_MYSQL_DATABASE_URL") else {
            eprintln!("skipping mysql order_exec benchmark: AIP132_MYSQL_DATABASE_URL is not set");
            return None;
        };
        let mut conn = diesel::mysql::MysqlConnection::establish(&url).expect("connect to mysql");
        diesel::sql_query("DROP TEMPORARY TABLE IF EXISTS aip132_bench_items")
            .execute(&mut conn)
            .unwrap();
        diesel::sql_query(
            "CREATE TEMPORARY TABLE aip132_bench_items (
                id INT PRIMARY KEY,
                name VARCHAR(255) NOT NULL,
                label VARCHAR(255) NOT NULL,
                priority INT NULL,
                meta JSON NOT NULL,
                raw_meta JSON NOT NULL
            )",
        )
        .execute(&mut conn)
        .unwrap();
        for i in 1..=ROW_COUNT {
            let id = i as i32;
            let name = format!("item-{:04}", (i * 7919) % ROW_COUNT);
            let label = name.clone();
            let priority = if i % 5 == 0 {
                None
            } else {
                Some(((i * 31) % 100) as i32)
            };
            let meta = serde_json::json!({ "scoreKey": format!("{:03}", (i * 17) % 1000) });
            let raw_meta =
                serde_json::json!({ "group": { "rank": format!("{:03}", (i * 29) % 1000) } });
            diesel::insert_into(aip132_bench_items::table)
                .values((
                    aip132_bench_items::id.eq(id),
                    aip132_bench_items::name.eq(name),
                    aip132_bench_items::label.eq(label),
                    aip132_bench_items::priority.eq(priority),
                    aip132_bench_items::meta.eq(meta),
                    aip132_bench_items::raw_meta.eq(raw_meta),
                ))
                .execute(&mut conn)
                .unwrap();
        }
        Some(conn)
    }

    pub fn run() {
        let Some(mut conn) = setup_conn() else {
            return;
        };
        let warmup = 10;
        let iterations = 50;
        let samples = 11;

        println!(
            "=== diesel-aip-132 order_exec benchmark ({}, {} rows) ===",
            backend_name(),
            ROW_COUNT
        );

        let cases: &[(&str, &str, ParseOptions)] = &[
            ("exec_default_order", "", ParseOptions::default()),
            ("exec_single_column", "title asc", ParseOptions::default()),
            (
                "exec_multi_with_tie_breaker",
                "priority desc, title asc",
                ParseOptions::default(),
            ),
            #[cfg(not(feature = "mysql-integration"))]
            (
                "exec_nulls_last",
                "priority desc nulls last",
                ParseOptions { allow_nulls: true },
            ),
            (
                "exec_jsonb_typed",
                "meta.score desc",
                ParseOptions::default(),
            ),
            (
                "exec_jsonb_untyped",
                "raw_meta.group.rank asc",
                ParseOptions::default(),
            ),
            (
                "exec_adapter_lower",
                "lower_title asc",
                ParseOptions::default(),
            ),
        ];

        for &(label, input, opts) in cases {
            bench(label, warmup, iterations, samples, || {
                let order = Item::compile_order_with_options(black_box(input), opts)
                    .unwrap()
                    .unwrap();
                aip132_bench_items::table
                    .select(aip132_bench_items::id)
                    .order(order)
                    .load::<i32>(&mut conn)
                    .unwrap()
            });
        }
    }
}

fn main() {
    #[cfg(any(
        feature = "sqlite-integration",
        feature = "mysql-integration",
        feature = "postgres-integration"
    ))]
    bench_impl::run();
    #[cfg(not(any(
        feature = "sqlite-integration",
        feature = "mysql-integration",
        feature = "postgres-integration"
    )))]
    eprintln!(
        "order_exec requires one of: --features sqlite-integration | mysql-integration | postgres-integration"
    );
}
