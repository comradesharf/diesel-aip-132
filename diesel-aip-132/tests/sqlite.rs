use diesel::prelude::*;
use diesel::sqlite::SqliteConnection;
use diesel_aip_132::{
    Aip132Jsonb, Aip132Order, Backend, Direction, NullsOrder, OrderAdapter, Ordering, ParseOptions,
};

diesel::table! {
    items (id) {
        id -> Integer,
        name -> Text,
        priority -> Nullable<Integer>,
        secret -> Text,
        meta -> Text,
        raw_meta -> Text,
    }
}

#[allow(dead_code)]
#[derive(Aip132Jsonb)]
struct Meta {
    #[aip132(rename = "score_key")]
    score: String,
}

struct LowerNameOrder;
impl OrderAdapter<items::name> for LowerNameOrder {
    fn order_expression(
        column: items::name,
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
    #[aip132(rename = "title", adapter = LowerNameOrder)]
    name: String,
    #[aip132(nulls_last)]
    priority: Option<i32>,
    #[aip132(skip)]
    secret: String,
    #[aip132(jsonb)]
    meta: Meta,
    raw_meta: serde_json::Value,
}

fn setup_conn() -> SqliteConnection {
    let mut conn = SqliteConnection::establish(":memory:").unwrap();
    diesel::sql_query(
        "CREATE TABLE items (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            priority INTEGER,
            secret TEXT NOT NULL,
            meta TEXT NOT NULL,
            raw_meta TEXT NOT NULL
        )",
    )
    .execute(&mut conn)
    .unwrap();
    diesel::sql_query(
        "INSERT INTO items (id, name, priority, secret, meta, raw_meta) VALUES
            (1, 'beta', NULL, 's1', '{\"score_key\":\"b\"}', '{\"k\":\"2\"}'),
            (2, 'Alpha', 10, 's2', '{\"score_key\":\"a\"}', '{\"k\":\"3\"}'),
            (3, 'gamma', 10, 's3', '{\"score_key\":\"c\"}', '{\"k\":\"1\"}'),
            (4, 'delta', 5, 's4', '{\"score_key\":\"d\"}', '{\"k\":\"4\"}')",
    )
    .execute(&mut conn)
    .unwrap();
    conn
}

#[test]
fn executes_default_order_with_nulls_last_and_tie_breaker() {
    let mut conn = setup_conn();
    let order = Item::compile_order("").unwrap().unwrap();
    let ids: Vec<i32> = items::table
        .select(items::id)
        .order(order)
        .load(&mut conn)
        .unwrap();
    assert_eq!(ids, vec![2, 3, 4, 1]);
}

#[test]
fn tie_breaker_deduplicates_when_already_in_user_order() {
    let order = Item::compile_order("id desc").unwrap().unwrap();
    let sql =
        diesel::debug_query::<Backend, _>(&items::table.select(items::id).order(order)).to_string();
    assert_eq!(sql.matches("`items`.`id`").count(), 2);
}

#[test]
fn supports_explicit_nulls_override() {
    let mut conn = setup_conn();
    let opts = ParseOptions { allow_nulls: true };
    let order = Item::compile_order_with_options("priority desc nulls first", opts)
        .unwrap()
        .unwrap();
    let ids: Vec<i32> = items::table
        .select(items::id)
        .order(order)
        .load(&mut conn)
        .unwrap();
    assert_eq!(ids, vec![1, 2, 3, 4]);
}

#[test]
fn supports_jsonb_derive_and_raw_value() {
    let mut conn = setup_conn();
    let order = Item::compile_order("meta.score asc").unwrap().unwrap();
    let ids: Vec<i32> = items::table
        .select(items::id)
        .order(order)
        .load(&mut conn)
        .unwrap();
    assert_eq!(ids, vec![2, 1, 3, 4]);

    let raw_order = Item::compile_order("raw_meta.k desc").unwrap().unwrap();
    let raw_ids: Vec<i32> = items::table
        .select(items::id)
        .order(raw_order)
        .load(&mut conn)
        .unwrap();
    assert_eq!(raw_ids, vec![4, 2, 1, 3]);

    assert!(Item::compile_order("meta.unknown asc").is_err());
    assert!(Item::compile_order("meta asc").is_err());
}

#[test]
fn rejects_skipped_and_unknown_fields() {
    assert!(Item::compile_order("secret asc").is_err());
    assert!(Item::compile_order("name asc").is_err());
    assert!(Item::compile_order("nonexistent desc").is_err());
}
