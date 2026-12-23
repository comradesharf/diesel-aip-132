use diesel::prelude::*;
use diesel::sqlite::SqliteConnection;
use diesel_aip_132::{Aip132Order, aip160::compile_order_or_ranking};
use diesel_aip_160::{
    Aip160Filter, CompiledQueryFilter, Direction as RankDirection, Predicate, QueryFilter,
    RankingSignal, SearchAdapter, search::SearchTerm,
};

diesel::table! {
    places (id) {
        id -> Integer,
        name -> Text,
    }
}

diesel::define_sql_function! {
    fn abs(value: diesel::sql_types::Integer) -> diesel::sql_types::Integer;
}

struct DistanceSearch;
impl SearchAdapter<places::table> for DistanceSearch {
    fn search(_: &SearchTerm) -> diesel_aip_160::anyhow::Result<Predicate<places::table>> {
        Ok(Box::new(places::id.ge(0)))
    }
    fn search_query(
        value: &SearchTerm,
    ) -> diesel_aip_160::anyhow::Result<CompiledQueryFilter<places::table>> {
        let center: i32 = value.text.parse()?;
        Ok(QueryFilter {
            predicate: Self::search(value)?,
            signals: vec![RankingSignal::new(
                "distance",
                abs(places::id - center),
                RankDirection::Ascending,
                "test.distance",
            )],
        })
    }
}

#[allow(dead_code)]
#[derive(Aip160Filter, Aip132Order)]
#[diesel(table_name = places)]
#[aip160(global_search_adapter = DistanceSearch)]
#[aip132(default_order = "name asc", tie_breaker = "id asc")]
struct Place {
    id: i32,
    name: String,
}

fn setup_conn() -> SqliteConnection {
    let mut conn = SqliteConnection::establish(":memory:").unwrap();
    diesel::sql_query("CREATE TABLE places (id INTEGER PRIMARY KEY, name TEXT NOT NULL)")
        .execute(&mut conn)
        .unwrap();
    diesel::sql_query(
        "INSERT INTO places (id, name) VALUES
            (1, 'charlie'),
            (5, 'bravo'),
            (10, 'alpha')",
    )
    .execute(&mut conn)
    .unwrap();
    conn
}

#[test]
fn empty_order_by_falls_back_to_ranking_signal() {
    let mut conn = setup_conn();
    let mut compiled = Place::compile_query_filter("6").unwrap().unwrap();
    let order = compile_order_or_ranking::<Place>("", &mut compiled, &["distance"])
        .unwrap()
        .unwrap();
    let ids: Vec<i32> = places::table
        .select(places::id)
        .filter(compiled.predicate)
        .order(order)
        .load(&mut conn)
        .unwrap();
    assert_eq!(ids, vec![5, 10, 1]);
}

#[test]
fn explicit_order_by_overrides_ranking_signal() {
    let mut conn = setup_conn();
    let mut compiled = Place::compile_query_filter("6").unwrap().unwrap();
    let order = compile_order_or_ranking::<Place>("name asc", &mut compiled, &["distance"])
        .unwrap()
        .unwrap();
    let ids: Vec<i32> = places::table
        .select(places::id)
        .filter(compiled.predicate)
        .order(order)
        .load(&mut conn)
        .unwrap();
    assert_eq!(ids, vec![10, 5, 1]);
}

#[test]
fn empty_order_by_without_matching_signal_falls_back_to_default_order() {
    let mut conn = setup_conn();
    let mut compiled = Place::compile_query_filter("6").unwrap().unwrap();
    let order = compile_order_or_ranking::<Place>("", &mut compiled, &["relevance"])
        .unwrap()
        .unwrap();
    let ids: Vec<i32> = places::table
        .select(places::id)
        .filter(compiled.predicate)
        .order(order)
        .load(&mut conn)
        .unwrap();
    assert_eq!(ids, vec![10, 5, 1]);
}
