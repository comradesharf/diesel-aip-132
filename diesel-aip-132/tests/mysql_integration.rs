use diesel::mysql::MysqlConnection;
use diesel::prelude::*;
use diesel_aip_132::{Aip132Jsonb, Aip132Order, Direction, NullsOrder, OrderAdapter, Ordering};

diesel::table! {
    aip132_mysql_items (id) {
        id -> Integer,
        name -> Text,
        priority -> Nullable<Integer>,
        meta -> Json,
        raw_meta -> Json,
    }
}

#[allow(dead_code)]
#[derive(Aip132Jsonb)]
struct Meta {
    #[serde(rename = "scoreKey")]
    score: String,
}

struct LowerNameOrder;
impl OrderAdapter<aip132_mysql_items::name> for LowerNameOrder {
    fn order_expression(
        column: aip132_mysql_items::name,
        path: &[String],
        direction: Direction,
        nulls: Option<NullsOrder>,
    ) -> diesel_aip_132::anyhow::Result<Ordering<aip132_mysql_items::table>> {
        diesel_aip_132::anyhow::ensure!(path.is_empty(), "unexpected sub-path");
        diesel::define_sql_function!(fn lower(x: diesel::sql_types::Text) -> diesel::sql_types::Text);
        Ordering::from_expression(lower(column), direction, nulls)
    }
}

#[allow(dead_code)]
#[derive(Aip132Order)]
#[diesel(table_name = aip132_mysql_items)]
#[aip132(default_order = "priority desc, title asc", tie_breaker = "id asc")]
struct Item {
    id: i32,
    #[aip132(rename = "title", adapter = LowerNameOrder)]
    name: String,
    priority: Option<i32>,
    #[aip132(jsonb)]
    meta: Meta,
    raw_meta: serde_json::Value,
}

fn connect() -> MysqlConnection {
    let url = std::env::var("AIP132_MYSQL_DATABASE_URL")
        .expect("AIP132_MYSQL_DATABASE_URL must be set for mysql integration tests");
    let mut conn = MysqlConnection::establish(&url).expect("connect to mysql");
    diesel::sql_query("DROP TEMPORARY TABLE IF EXISTS aip132_mysql_items")
        .execute(&mut conn)
        .unwrap();
    diesel::sql_query(
        "CREATE TEMPORARY TABLE aip132_mysql_items (
            id INT PRIMARY KEY,
            name VARCHAR(255) NOT NULL,
            priority INT NULL,
            meta JSON NOT NULL,
            raw_meta JSON NOT NULL
        )",
    )
    .execute(&mut conn)
    .unwrap();
    diesel::sql_query(
        "INSERT INTO aip132_mysql_items (id, name, priority, meta, raw_meta) VALUES
            (1, 'beta', NULL, '{\"scoreKey\":\"b\"}', '{\"k\":\"2\"}'),
            (2, 'Alpha', 10, '{\"scoreKey\":\"a\"}', '{\"k\":\"3\"}'),
            (3, 'gamma', 10, '{\"scoreKey\":\"c\"}', '{\"k\":\"1\"}'),
            (4, 'delta', 5, '{\"scoreKey\":\"d\"}', '{\"k\":\"4\"}')",
    )
    .execute(&mut conn)
    .unwrap();
    conn
}

#[test]
#[ignore = "requires AIP132_MYSQL_DATABASE_URL"]
fn mysql_executes_default_jsonb_and_adapter_ordering() {
    let mut conn = connect();

    let default_order = Item::compile_order("").unwrap().unwrap();
    let ids: Vec<i32> = aip132_mysql_items::table
        .select(aip132_mysql_items::id)
        .order(default_order)
        .load(&mut conn)
        .unwrap();
    // MySQL orders NULLs last for DESC naturally.
    assert_eq!(ids, vec![2, 3, 4, 1]);

    let jsonb_order = Item::compile_order("meta.score asc").unwrap().unwrap();
    let ids: Vec<i32> = aip132_mysql_items::table
        .select(aip132_mysql_items::id)
        .order(jsonb_order)
        .load(&mut conn)
        .unwrap();
    assert_eq!(ids, vec![2, 1, 3, 4]);

    let raw_order = Item::compile_order("raw_meta.k desc").unwrap().unwrap();
    let ids: Vec<i32> = aip132_mysql_items::table
        .select(aip132_mysql_items::id)
        .order(raw_order)
        .load(&mut conn)
        .unwrap();
    assert_eq!(ids, vec![4, 2, 1, 3]);
}
