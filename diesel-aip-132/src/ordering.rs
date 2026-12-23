//! Typed Diesel `ORDER BY` expressions with explicit direction and NULL placement.

use std::marker::PhantomData;

use anyhow::Result;
use diesel::{
    BoxableExpression, Expression, QueryResult,
    expression::{AppearsOnTable, ValidGrouping, is_aggregate::No},
    query_builder::{AstPass, QueryFragment, QueryId},
};

use crate::{
    diesel_helpers::Backend,
    parser::{Direction, NullsOrder},
};

/// A validated, nonaggregate Diesel `ORDER BY` clause for table `T`.
///
/// Pass directly to `.order(ordering)` on a Diesel query.
pub struct Ordering<T> {
    terms: Vec<CompiledTerm>,
    table: PhantomData<fn() -> T>,
}

struct CompiledTerm {
    kind: TermKind,
    path: Option<String>,
}

enum TermKind {
    Directed {
        expression: Box<dyn QueryFragment<Backend> + Send>,
        direction: Direction,
        nulls: Option<NullsOrder>,
    },
    Prebuilt(Box<dyn QueryFragment<Backend> + Send>),
}

impl<T> Ordering<T> {
    /// Construct an empty ordering clause.
    pub fn empty() -> Self {
        Self {
            terms: Vec::new(),
            table: PhantomData,
        }
    }

    /// Construct a single-term ordering from a typed, nonaggregate Diesel expression.
    ///
    /// Rejects `nulls: Some(_)` on MySQL because MySQL does not support native
    /// `NULLS FIRST` / `NULLS LAST` syntax.
    pub fn from_expression<E>(
        expression: E,
        direction: Direction,
        nulls: Option<NullsOrder>,
    ) -> Result<Self>
    where
        E: BoxableExpression<T, Backend> + 'static,
    {
        validate_nulls_support(nulls)?;
        Ok(Self {
            terms: vec![CompiledTerm {
                kind: TermKind::Directed {
                    expression: Box::new(expression),
                    direction,
                    nulls,
                },
                path: None,
            }],
            table: PhantomData,
        })
    }

    /// Attach a canonical field path for tie-breaker deduplication.
    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        let path = path.into();
        if let Some(term) = self.terms.first_mut() {
            term.path = Some(path);
        }
        self
    }

    /// Wrap an already-built `QueryFragment<Backend>` ORDER BY clause (for example,
    /// a `diesel-aip-160` ranking `Ordering<T>`).
    pub fn from_prebuilt(fragment: Box<dyn QueryFragment<Backend> + Send>) -> Self {
        Self {
            terms: vec![CompiledTerm {
                kind: TermKind::Prebuilt(fragment),
                path: None,
            }],
            table: PhantomData,
        }
    }

    /// Returns `true` when there are no ordering terms.
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// Number of ordering terms.
    pub fn len(&self) -> usize {
        self.terms.len()
    }

    /// Returns `true` if any term is already tagged with the given canonical path.
    pub fn has_path(&self, path: &str) -> bool {
        self.terms
            .iter()
            .any(|term| term.path.as_deref() == Some(path))
    }

    /// Append all terms from `other` onto `self`.
    pub fn then_append(&mut self, other: Ordering<T>) {
        self.terms.extend(other.terms);
    }

    /// Convert into `Option<Ordering<T>>`, returning `None` when empty.
    pub fn into_option(self) -> Option<Self> {
        if self.terms.is_empty() {
            None
        } else {
            Some(self)
        }
    }
}

/// Validate that the active database backend supports `NULLS FIRST` / `NULLS LAST`.
pub(crate) fn validate_nulls_support(nulls: Option<NullsOrder>) -> Result<()> {
    #[cfg(feature = "mysql")]
    if let Some(order) = nulls {
        let label = match order {
            NullsOrder::First => "NULLS FIRST",
            NullsOrder::Last => "NULLS LAST",
        };
        anyhow::bail!("MySQL does not support native `{label}` ordering");
    }
    #[cfg(not(feature = "mysql"))]
    let _ = nulls;
    Ok(())
}

impl<T> std::fmt::Debug for Ordering<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ordering")
            .field("term_count", &self.terms.len())
            .finish()
    }
}

impl<T> Expression for Ordering<T> {
    type SqlType = diesel::expression::expression_types::NotSelectable;
}

impl<T> AppearsOnTable<T> for Ordering<T> {}

impl<T> ValidGrouping<()> for Ordering<T> {
    type IsAggregate = No;
}

impl<T> QueryId for Ordering<T> {
    type QueryId = ();
    const HAS_STATIC_QUERY_ID: bool = false;
}

impl<T> QueryFragment<Backend> for Ordering<T> {
    fn walk_ast<'b>(&'b self, mut out: AstPass<'_, 'b, Backend>) -> QueryResult<()> {
        for (i, term) in self.terms.iter().enumerate() {
            if i != 0 {
                out.push_sql(", ");
            }
            match &term.kind {
                TermKind::Directed {
                    expression,
                    direction,
                    nulls,
                } => {
                    expression.walk_ast(out.reborrow())?;
                    out.push_sql(match direction {
                        Direction::Asc => " ASC",
                        Direction::Desc => " DESC",
                    });
                    if let Some(nulls_order) = nulls {
                        #[cfg(feature = "mysql")]
                        {
                            let label = match nulls_order {
                                NullsOrder::First => "NULLS FIRST",
                                NullsOrder::Last => "NULLS LAST",
                            };
                            return Err(diesel::result::Error::QueryBuilderError(
                                format!("MySQL does not support native `{label}` ordering").into(),
                            ));
                        }
                        #[cfg(not(feature = "mysql"))]
                        {
                            out.push_sql(match nulls_order {
                                NullsOrder::First => " NULLS FIRST",
                                NullsOrder::Last => " NULLS LAST",
                            });
                        }
                    }
                }
                TermKind::Prebuilt(fragment) => {
                    fragment.walk_ast(out.reborrow())?;
                }
            }
        }
        Ok(())
    }
}
