#![doc = include_str!("../README.md")]

#[cfg(all(
    feature = "aip-160",
    any(feature = "sqlite", feature = "mysql", feature = "postgres")
))]
pub mod aip160;
#[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
pub mod compiler;
#[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
pub mod diesel_helpers;
#[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
pub mod jsonb;
#[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
pub mod ordering;
pub mod parser;

pub use anyhow;
#[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
pub use compiler::Aip132Order;
#[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
pub use diesel;
pub use diesel_aip_132_derive::{Aip132Jsonb, Aip132Order};
#[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
pub use diesel_helpers::{Backend, OrderAdapter};
#[cfg(any(feature = "sqlite", feature = "mysql", feature = "postgres"))]
pub use ordering::Ordering;
pub use parser::{
    Direction, MAX_ORDER_BYTES, MAX_ORDER_TERMS, MAX_PATH_DEPTH, NullsOrder, OrderTerm,
    ParseOptions, parse_order_by, parse_order_by_with_options,
};
pub use serde_json;

/// Map an ordering path's first JSONB segment to its stored JSON key.
///
/// Derived structs accept only their registered Rust field names.
/// `serde_json::Value` accepts arbitrary keys. Later segments use stored JSON
/// keys directly.
#[diagnostic::on_unimplemented(
    message = "unsupported Aip132Jsonb type `{Self}`",
    label = "derive Aip132Jsonb on this struct or use serde_json::Value"
)]
pub trait JsonbPath {
    /// Return the stored JSON key, or `None` if this field is not registered.
    fn stored_key(field: &str) -> Option<&str>;
}

impl JsonbPath for serde_json::Value {
    fn stored_key(field: &str) -> Option<&str> {
        Some(field)
    }
}

#[cfg(any(
    all(feature = "sqlite", feature = "mysql"),
    all(feature = "sqlite", feature = "postgres"),
    all(feature = "mysql", feature = "postgres"),
))]
compile_error!("enable exactly one of the `sqlite`, `mysql`, or `postgres` features");
