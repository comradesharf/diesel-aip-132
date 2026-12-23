#[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
mod bench_impl {
    use std::hint::black_box;
    use std::time::Instant;

    use diesel_aip_132::{
        Aip132Jsonb, Aip132Order, Direction, NullsOrder, OrderAdapter, Ordering, ParseOptions,
        diesel, parse_order_by, parse_order_by_with_options,
    };

    #[cfg(feature = "postgres")]
    diesel::table! {
        items (id) {
            id -> Integer,
            name -> Text,
            label -> Text,
            priority -> Nullable<Integer>,
            secret -> Text,
            meta -> Jsonb,
            raw_meta -> Jsonb,
        }
    }

    #[cfg(feature = "mysql")]
    diesel::table! {
        items (id) {
            id -> Integer,
            name -> Text,
            label -> Text,
            priority -> Nullable<Integer>,
            secret -> Text,
            meta -> Json,
            raw_meta -> Json,
        }
    }

    #[cfg(feature = "sqlite")]
    diesel::table! {
        items (id) {
            id -> Integer,
            name -> Text,
            label -> Text,
            priority -> Nullable<Integer>,
            secret -> Text,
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
    impl OrderAdapter<items::label> for LowerLabelOrder {
        fn order_expression(
            column: items::label,
            path: &[String],
            direction: Direction,
            nulls: Option<NullsOrder>,
        ) -> diesel_aip_132::anyhow::Result<Ordering<items::table>> {
            diesel_aip_132::anyhow::ensure!(path.is_empty(), "unexpected sub-path");
            diesel::define_sql_function!(fn lower(x: diesel::sql_types::Text) -> diesel::sql_types::Text);
            Ordering::from_expression(lower(column), direction, nulls)
        }
    }

    #[allow(dead_code)]
    #[derive(Aip132Order)]
    #[diesel(table_name = items)]
    #[aip132(default_order = "priority desc, title asc", tie_breaker = "id asc")]
    struct Item {
        id: i32,
        #[aip132(rename = "title")]
        name: String,
        #[aip132(rename = "lower_title", adapter = LowerLabelOrder)]
        label: String,
        #[cfg_attr(not(feature = "mysql"), aip132(nulls_last))]
        priority: Option<i32>,
        #[aip132(skip)]
        secret: String,
        #[aip132(jsonb)]
        meta: Meta,
        raw_meta: serde_json::Value,
    }

    fn backend_name() -> &'static str {
        #[cfg(feature = "postgres")]
        return "postgres";
        #[cfg(feature = "mysql")]
        return "mysql";
        #[cfg(feature = "sqlite")]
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
        let median = times_ns[samples / 2];
        let p95 = times_ns[(samples * 95) / 100];
        let ops_per_sec = 1_000_000_000.0 / median;
        println!(
            "{name:<32} median={median:>8.1} ns/op  p95={p95:>8.1} ns/op  ({ops_per_sec:>10.0} ops/s)"
        );
    }

    pub fn run() {
        let warmup = 500;
        let iterations = 5_000;
        let samples = 21;
        let allow_nulls = ParseOptions { allow_nulls: true };

        println!(
            "=== diesel-aip-132 order_compile benchmark ({}) ===",
            backend_name()
        );
        bench("parse_only_simple", warmup, iterations, samples, || {
            parse_order_by(black_box("priority desc, title asc")).unwrap()
        });
        bench(
            "parse_only_nested_nulls",
            warmup,
            iterations,
            samples,
            || {
                parse_order_by_with_options(
                    black_box("meta.score desc nulls last, title asc"),
                    allow_nulls,
                )
                .unwrap()
            },
        );
        bench(
            "default_and_tie_breaker",
            warmup,
            iterations,
            samples,
            || Item::compile_order(black_box("")).unwrap(),
        );
        bench("single_column", warmup, iterations, samples, || {
            Item::compile_order(black_box("title asc")).unwrap()
        });
        bench("multi_column_dedup", warmup, iterations, samples, || {
            Item::compile_order(black_box("priority desc, title asc, id desc")).unwrap()
        });
        bench("jsonb_typed_path", warmup, iterations, samples, || {
            Item::compile_order(black_box("meta.score desc")).unwrap()
        });
        bench("jsonb_untyped_nested", warmup, iterations, samples, || {
            Item::compile_order(black_box("raw_meta.author.name asc")).unwrap()
        });
        bench("adapter_order", warmup, iterations, samples, || {
            Item::compile_order(black_box("lower_title asc")).unwrap()
        });
    }
}

fn main() {
    #[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
    bench_impl::run();
    #[cfg(not(any(feature = "sqlite", feature = "mysql", feature = "postgres")))]
    eprintln!("order_compile requires one of: --features sqlite | mysql | postgres");
}
