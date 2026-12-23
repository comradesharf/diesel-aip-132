use diesel_aip_132::{
    Direction, MAX_ORDER_BYTES, MAX_ORDER_TERMS, MAX_PATH_DEPTH, NullsOrder, OrderTerm,
    ParseOptions, parse_order_by, parse_order_by_with_options,
};

#[test]
fn parses_empty_and_whitespace() {
    assert_eq!(parse_order_by("").unwrap(), vec![]);
    assert_eq!(parse_order_by("   \t\n  ").unwrap(), vec![]);
}

#[test]
fn parses_fields_and_directions_case_insensitively() {
    let terms = parse_order_by("created_at DESC, metadata.author.name Asc, id").unwrap();
    assert_eq!(
        terms,
        vec![
            OrderTerm {
                path: vec!["created_at".into()],
                direction: Direction::Desc,
                nulls: None,
            },
            OrderTerm {
                path: vec!["metadata".into(), "author".into(), "name".into()],
                direction: Direction::Asc,
                nulls: None,
            },
            OrderTerm {
                path: vec!["id".into()],
                direction: Direction::Asc,
                nulls: None,
            },
        ]
    );
}

#[test]
fn nulls_modifier_requires_option() {
    assert!(parse_order_by("priority desc nulls last").is_err());

    let opts = ParseOptions { allow_nulls: true };
    let terms =
        parse_order_by_with_options("priority DESC NULLS LAST, name nulls first", opts).unwrap();
    assert_eq!(terms[0].nulls, Some(NullsOrder::Last));
    assert_eq!(terms[1].nulls, Some(NullsOrder::First));
}

#[test]
fn rejects_duplicates_and_empty_segments() {
    assert!(parse_order_by("created_at desc, created_at asc").is_err());
    assert!(parse_order_by("a,,b").is_err());
    assert!(parse_order_by("a, ").is_err());
    assert!(parse_order_by(", a").is_err());
    assert!(parse_order_by("a..b").is_err());
    assert!(parse_order_by("1bad").is_err());
    assert!(parse_order_by("bad-ident").is_err());
    assert!(parse_order_by("a; DROP TABLE users").is_err());
}

#[test]
fn enforces_limits() {
    let too_long = "a".repeat(MAX_ORDER_BYTES + 1);
    assert!(parse_order_by(&too_long).is_err());

    let too_many = (0..=MAX_ORDER_TERMS)
        .map(|i| format!("f{i}"))
        .collect::<Vec<_>>()
        .join(",");
    assert!(parse_order_by(&too_many).is_err());

    let too_deep = (0..=MAX_PATH_DEPTH)
        .map(|i| format!("p{i}"))
        .collect::<Vec<_>>()
        .join(".");
    assert!(parse_order_by(&too_deep).is_err());
}
