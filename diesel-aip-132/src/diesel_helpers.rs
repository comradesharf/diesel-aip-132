//! Backend alias, custom `OrderAdapter` trait, and column ordering helpers.

use anyhow::Result;
use diesel::{BoxableExpression, Column};

#[cfg(feature = "mysql")]
pub use diesel::mysql::Mysql as Backend;
#[cfg(feature = "postgres")]
pub use diesel::pg::Pg as Backend;
#[cfg(feature = "sqlite")]
pub use diesel::sqlite::Sqlite as Backend;

use crate::{
    ordering::Ordering,
    parser::{Direction, NullsOrder},
};

/// Application-owned ordering adapter selected with `#[aip132(adapter = MyAdapter)]`.
///
/// Receives the column, any trailing sub-path segments (empty for direct column
/// ordering, non-empty for dotted paths like `metadata.score`), direction, and
/// resolved `NULLS` placement. Bind all dynamic values; SQL structure must come
/// from trusted application code.
pub trait OrderAdapter<C: Column> {
    /// Construct a typed [`Ordering`] for the given column and parsed term.
    fn order_expression(
        column: C,
        path: &[String],
        direction: Direction,
        nulls: Option<NullsOrder>,
    ) -> Result<Ordering<C::Table>>;
}

/// Build an [`Ordering`] directly from a Diesel column.
pub fn order_column<C>(
    column: C,
    path: &[String],
    direction: Direction,
    nulls: Option<NullsOrder>,
) -> Result<Ordering<C::Table>>
where
    C: Column + BoxableExpression<C::Table, Backend> + 'static,
{
    anyhow::ensure!(
        path.is_empty(),
        "field `{}` does not support nested path segments `{}`",
        C::NAME,
        path.join(".")
    );
    Ordering::from_expression(column, direction, nulls)
}
