//! Cross-backend parameterized JSONB text extraction ordering helpers.

use anyhow::{Result, bail};
use diesel::{
    Column, Expression, QueryResult,
    expression::{AppearsOnTable, SelectableExpression, ValidGrouping, is_aggregate::No},
    query_builder::{AstPass, QueryFragment, QueryId},
    sql_types::{Nullable, Text},
};

use crate::{
    JsonbPath,
    diesel_helpers::Backend,
    ordering::Ordering,
    parser::{Direction, NullsOrder},
};

/// Build a parameterized JSONB text-extraction [`Ordering`] for a registered column.
///
/// The first path segment is validated and mapped through `T: JsonbPath`:
/// - Structs deriving `Aip132Jsonb` allow only their registered field names.
/// - `serde_json::Value` allows arbitrary keys.
///
/// Ordering directly on the root JSONB column (empty `path`) is rejected unless
/// a custom [`crate::diesel_helpers::OrderAdapter`] is configured.
pub fn order_jsonb<T, C>(
    column: C,
    path: &[String],
    direction: Direction,
    nulls: Option<NullsOrder>,
) -> Result<Ordering<C::Table>>
where
    T: JsonbPath,
    C: Column + QueryFragment<Backend> + Send + 'static,
{
    let Some((first, rest)) = path.split_first() else {
        bail!(
            "cannot order directly on JSONB column `{}` without a sub-field path; use a dotted path or #[aip132(adapter = ...)]",
            C::NAME
        );
    };

    let Some(mapped_first) = T::stored_key(first) else {
        bail!("unknown JSONB field `{first}` on column `{}`", C::NAME);
    };

    let resolved: Vec<String> = std::iter::once(mapped_first.to_owned())
        .chain(rest.iter().cloned())
        .collect();

    let extract = JsonbTextExtract {
        column,
        #[cfg(feature = "postgres")]
        path: resolved,
        #[cfg(any(feature = "mysql", feature = "sqlite"))]
        json_path: format_json_path(&resolved),
    };

    Ordering::from_expression(extract, direction, nulls)
}

#[cfg(any(feature = "mysql", feature = "sqlite"))]
fn format_json_path(segments: &[String]) -> String {
    let mut out = String::from("$");
    for segment in segments {
        let simple = !segment.is_empty()
            && segment.chars().enumerate().all(|(i, c)| {
                if i == 0 {
                    c.is_ascii_alphabetic() || c == '_'
                } else {
                    c.is_ascii_alphanumeric() || c == '_'
                }
            });
        out.push('.');
        if simple {
            out.push_str(segment);
        } else {
            out.push('"');
            for ch in segment.chars() {
                if ch == '"' || ch == '\\' {
                    out.push('\\');
                }
                out.push(ch);
            }
            out.push('"');
        }
    }
    out
}

struct JsonbTextExtract<C> {
    column: C,
    #[cfg(feature = "postgres")]
    path: Vec<String>,
    #[cfg(any(feature = "mysql", feature = "sqlite"))]
    json_path: String,
}

impl<C: Column> Expression for JsonbTextExtract<C> {
    type SqlType = Nullable<Text>;
}

impl<C: Column> AppearsOnTable<C::Table> for JsonbTextExtract<C> {}

impl<C: Column> SelectableExpression<C::Table> for JsonbTextExtract<C> {}

impl<C: Column> ValidGrouping<()> for JsonbTextExtract<C> {
    type IsAggregate = No;
}

impl<C: Column> QueryId for JsonbTextExtract<C> {
    type QueryId = ();
    const HAS_STATIC_QUERY_ID: bool = false;
}

impl<C: Column + QueryFragment<Backend>> QueryFragment<Backend> for JsonbTextExtract<C> {
    fn walk_ast<'b>(&'b self, mut out: AstPass<'_, 'b, Backend>) -> QueryResult<()> {
        #[cfg(feature = "postgres")]
        {
            self.column.walk_ast(out.reborrow())?;
            out.push_sql(" #>> ");
            out.push_bind_param::<diesel::sql_types::Array<Text>, _>(&self.path)?;
            Ok(())
        }
        #[cfg(feature = "mysql")]
        {
            out.push_sql("JSON_UNQUOTE(JSON_EXTRACT(");
            self.column.walk_ast(out.reborrow())?;
            out.push_sql(", ");
            out.push_bind_param::<Text, _>(&self.json_path)?;
            out.push_sql("))");
            Ok(())
        }
        #[cfg(feature = "sqlite")]
        {
            out.push_sql("json_extract(");
            self.column.walk_ast(out.reborrow())?;
            out.push_sql(", ");
            out.push_bind_param::<Text, _>(&self.json_path)?;
            out.push_sql(")");
            Ok(())
        }
    }
}
