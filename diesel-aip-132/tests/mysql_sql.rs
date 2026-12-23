use diesel::prelude::*;
use diesel_aip_132::{Aip132Order, Backend};

diesel::table! {
    articles (id) {
        id -> Integer,
        priority -> Nullable<Integer>,
        raw_meta -> Json,
    }
}

#[allow(dead_code)]
#[derive(Aip132Order)]
#[diesel(table_name = articles)]
#[aip132(tie_breaker = "id asc")]
struct Article {
    id: i32,
    #[aip132(nulls_last)]
    priority: Option<i32>,
    raw_meta: serde_json::Value,
}

#[test]
fn generates_mysql_json_extract_and_rejects_nulls() {
    let order = Article::compile_order("raw_meta.author desc")
        .unwrap()
        .unwrap();
    let sql = diesel::debug_query::<Backend, _>(&articles::table.select(articles::id).order(order))
        .to_string();
    assert!(
        sql.contains("JSON_UNQUOTE(JSON_EXTRACT(`articles`.`raw_meta`, ?)) DESC"),
        "sql was: {sql}"
    );
    assert!(sql.contains("$.author"), "sql was: {sql}");

    let err = Article::compile_order("priority desc").unwrap_err();
    assert!(
        err.to_string().contains("MySQL does not support native"),
        "unexpected err: {err}"
    );
}
