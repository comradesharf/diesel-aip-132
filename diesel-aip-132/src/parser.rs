//! AIP-132 `order_by` syntax parser, independent of field types and Diesel backends.
//!
//! Accepts comma-separated field paths with optional case-insensitive `asc`/`desc`
//! direction modifiers. When [`ParseOptions::allow_nulls`] is enabled, optional
//! case-insensitive `nulls first`/`nulls last` modifiers are also accepted.

use std::collections::BTreeSet;

use anyhow::{Result, bail, ensure};

/// Maximum UTF-8 input size accepted by [`parse_order_by`].
pub const MAX_ORDER_BYTES: usize = 4_096;
/// Maximum number of comma-separated ordering terms.
pub const MAX_ORDER_TERMS: usize = 32;
/// Maximum dot-separated segments in a field path (e.g., `meta.author.name` = 3).
pub const MAX_PATH_DEPTH: usize = 8;

/// Sort direction for an ordering term.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    Asc,
    Desc,
}

/// Optional NULL placement modifier for an ordering term.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NullsOrder {
    First,
    Last,
}

/// A parsed AIP-132 `order_by` term before field allowlist validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderTerm {
    /// Dot-separated path segments (e.g., `["metadata", "created_at"]`).
    pub path: Vec<String>,
    /// Sort direction (defaults to [`Direction::Asc`]).
    pub direction: Direction,
    /// Optional explicit NULL placement (only parsed when [`ParseOptions::allow_nulls`] is true).
    pub nulls: Option<NullsOrder>,
}

impl OrderTerm {
    /// Join path segments with `.` to form the canonical field path.
    pub fn canonical_path(&self) -> String {
        self.path.join(".")
    }
}

/// Parser configuration flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParseOptions {
    /// When `true`, accept optional `NULLS FIRST` / `NULLS LAST` (case-insensitive)
    /// modifiers in user input.
    pub allow_nulls: bool,
}

/// Parse an AIP-132 `order_by` string using default options.
///
/// Empty or whitespace-only input returns `Ok(Vec::new())`.
pub fn parse_order_by(input: &str) -> Result<Vec<OrderTerm>> {
    parse_order_by_with_options(input, ParseOptions::default())
}

/// Parse an AIP-132 `order_by` string with explicit [`ParseOptions`].
///
/// Empty or whitespace-only input returns `Ok(Vec::new())`.
/// Enforces [`MAX_ORDER_BYTES`], [`MAX_ORDER_TERMS`], [`MAX_PATH_DEPTH`], strict
/// identifier syntax, and rejects duplicate field paths.
pub fn parse_order_by_with_options(input: &str, options: ParseOptions) -> Result<Vec<OrderTerm>> {
    ensure!(
        input.len() <= MAX_ORDER_BYTES,
        "order_by input exceeds maximum size of {MAX_ORDER_BYTES} bytes"
    );

    if input.trim().is_empty() {
        return Ok(Vec::new());
    }

    let mut terms = Vec::new();
    let mut seen_paths = BTreeSet::new();
    let mut offset = 0usize;

    for raw_part in input.split(',') {
        let part_start = offset;
        offset += raw_part.len() + 1;

        let trimmed_leading = raw_part.trim_start();
        let leading_ws = raw_part.len() - trimmed_leading.len();
        let trimmed = trimmed_leading.trim_end();

        if trimmed.is_empty() {
            bail!(
                "empty ordering term at byte offset {}",
                part_start + leading_ws
            );
        }

        ensure!(
            terms.len() < MAX_ORDER_TERMS,
            "order_by exceeds maximum of {MAX_ORDER_TERMS} terms"
        );

        let term_offset = part_start + leading_ws;
        let term = parse_term(trimmed, term_offset, options)?;
        let canonical = term.canonical_path();

        ensure!(
            seen_paths.insert(canonical.clone()),
            "duplicate ordering field `{canonical}` at byte offset {term_offset}"
        );

        terms.push(term);
    }

    Ok(terms)
}

fn parse_term(input: &str, base_offset: usize, options: ParseOptions) -> Result<OrderTerm> {
    let words: Vec<&str> = input.split_whitespace().collect();
    if words.is_empty() {
        bail!("empty ordering term at byte offset {base_offset}");
    }

    let path = parse_field_path(words[0], base_offset)?;
    let mut direction = Direction::Asc;
    let mut nulls = None;
    let mut idx = 1usize;

    if idx < words.len() {
        if words[idx].eq_ignore_ascii_case("asc") {
            direction = Direction::Asc;
            idx += 1;
        } else if words[idx].eq_ignore_ascii_case("desc") {
            direction = Direction::Desc;
            idx += 1;
        }
    }

    if idx < words.len() && words[idx].eq_ignore_ascii_case("nulls") {
        ensure!(
            options.allow_nulls,
            "NULLS ordering modifier is not allowed in order_by input at byte offset {base_offset}"
        );
        idx += 1;
        let Some(placement) = words.get(idx) else {
            bail!(
                "expected `first` or `last` after `nulls` for field `{}` at byte offset {base_offset}",
                path.join(".")
            );
        };
        if placement.eq_ignore_ascii_case("first") {
            nulls = Some(NullsOrder::First);
        } else if placement.eq_ignore_ascii_case("last") {
            nulls = Some(NullsOrder::Last);
        } else {
            bail!(
                "unexpected modifier `{placement}` after `nulls` (expected `first` or `last`) at byte offset {base_offset}"
            );
        }
        idx += 1;
    }

    if idx < words.len() {
        bail!(
            "unexpected token `{}` in ordering term `{input}` at byte offset {base_offset}",
            words[idx]
        );
    }

    Ok(OrderTerm {
        path,
        direction,
        nulls,
    })
}

fn parse_field_path(raw: &str, base_offset: usize) -> Result<Vec<String>> {
    let mut segments = Vec::new();

    for segment in raw.split('.') {
        if segment.is_empty() {
            bail!("empty path segment in `{raw}` at byte offset {base_offset}");
        }
        ensure!(
            segments.len() < MAX_PATH_DEPTH,
            "field path `{raw}` exceeds maximum depth of {MAX_PATH_DEPTH} segments"
        );
        validate_identifier(segment, raw, base_offset)?;
        segments.push(segment.to_owned());
    }

    Ok(segments)
}

fn validate_identifier(segment: &str, full_path: &str, base_offset: usize) -> Result<()> {
    let mut chars = segment.chars();
    let Some(first) = chars.next() else {
        bail!("empty identifier in `{full_path}` at byte offset {base_offset}");
    };
    ensure!(
        first.is_ascii_alphabetic() || first == '_',
        "invalid identifier `{segment}` in `{full_path}` at byte offset {base_offset}: must start with ASCII letter or `_`"
    );
    for ch in chars {
        ensure!(
            ch.is_ascii_alphanumeric() || ch == '_',
            "invalid character `{ch}` in identifier `{segment}` at byte offset {base_offset}"
        );
    }
    Ok(())
}
