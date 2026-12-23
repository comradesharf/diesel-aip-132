use diesel::prelude::*;
use diesel_aip_132::{Aip132Jsonb, Aip132Order, Backend};

diesel::table! {
    articles (id) {
        id -> Integer,
        title -> Text,
        priority -> Nullable<Integer>,
        metadata -> Json,
    }
}

#[allow(dead_code)]
#[derive(Aip132Jsonb)]
struct Metadata {
    #[serde(rename = "scoreKey")]
    score: String,
}

#[allow(dead_code)]
#[derive(Aip132Order)]
#[diesel(table_name = articles)]
#[aip132(default_order = "priority desc, title asc", tie_breaker = "id asc")]
struct Article {
    id: i32,
    title: String,
    // MySQL does not support native NULLS FIRST / NULLS LAST ordering.
    priority: Option<i32>,
    #[aip132(jsonb)]
    metadata: Metadata,
}

fn main() -> diesel_aip_132::anyhow::Result<()> {
    for input in ["", "priority desc", "metadata.score desc, id desc"] {
        let order = Article::compile_order(input)?.unwrap();
        let query = articles::table.select(articles::id).order(order);
        println!(
            "order_by={input:?} => {}",
            diesel::debug_query::<Backend, _>(&query)
        );
    }
    Ok(())
}
