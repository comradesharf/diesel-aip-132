use diesel::prelude::*;
use diesel_aip_132::{Aip132Jsonb, Aip132Order, Backend};

diesel::table! {
    articles (id) {
        id -> Integer,
        priority -> Nullable<Integer>,
        meta -> Jsonb,
    }
}

#[allow(dead_code)]
#[derive(Aip132Jsonb)]
struct Meta {
    #[serde(rename = "authorName")]
    author_name: String,
}

#[allow(dead_code)]
#[derive(Aip132Order)]
#[diesel(table_name = articles)]
#[aip132(tie_breaker = "id asc")]
struct Article {
    id: i32,
    #[aip132(nulls_last)]
    priority: Option<i32>,
    #[aip132(jsonb)]
    meta: Meta,
}

#[test]
fn generates_postgres_nulls_and_bound_jsonb_path() {
    let order = Article::compile_order("priority desc, meta.author_name asc")
        .unwrap()
        .unwrap();
    let sql = diesel::debug_query::<Backend, _>(&articles::table.select(articles::id).order(order))
        .to_string();
    assert!(sql.contains("DESC NULLS LAST"), "sql was: {sql}");
    assert!(sql.contains("#>> $1"), "sql was: {sql}");
    assert!(sql.contains("\"articles\".\"id\" ASC"), "sql was: {sql}");
    assert!(sql.contains("authorName"), "sql was: {sql}");
}
