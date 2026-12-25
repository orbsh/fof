//! M1 spec tests: JSON shape, closed grammar, validation diagnostics with paths, schema export.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Code, Diagnostic, Mark, Path, Spec, validate};
use serde_json::{Value as Json, json};

fn parse(text: &str) -> Spec {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("spec parse failed: {e}\n{text}"))
}

fn diagnostics(spec: &Spec) -> Vec<Diagnostic> {
    match validate(spec) {
        Ok(()) => Vec::new(),
        Err(errors) => errors.into_vec(),
    }
}

fn assert_ok(text: &str) -> Spec {
    let spec = parse(text);
    let found = diagnostics(&spec);
    assert!(found.is_empty(), "expected no diagnostics, got {found:?}");
    spec
}

fn assert_has(text: &str, path: &str, code: Code) -> Vec<Diagnostic> {
    let spec = parse(text);
    let found = diagnostics(&spec);
    assert!(
        found
            .iter()
            .any(|d| d.path.to_string() == path && d.code == code),
        "expected {path} {code:?}, got {found:?}"
    );
    found
}

fn sample(rows: Json, mark: &str, encoding: Json) -> String {
    json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "mark": mark,
        "encoding": encoding,
    })
    .to_string()
}

const BAR_ROWS: fn() -> Json = || {
    json!([
        {"id": "r1", "fields": {"month": "Jan", "sales": 12}},
        {"id": "r2", "fields": {"month": "Feb", "sales": 18}}
    ])
};

const BAR_ENCODING: fn() -> Json = || {
    json!({
        "x": {"field": "month", "scale": "band"},
        "y": {"field": "sales", "scale": "linear"}
    })
};

#[test]
fn examples_parse_validate_and_round_trip() {
    for text in [
        include_str!("../../../examples/bar.json"),
        include_str!("../../../examples/line-series.json"),
        include_str!("../../../examples/aggregate.json"),
    ] {
        let spec = assert_ok(text);
        let value = serde_json::to_value(&spec).unwrap();
        let expected: Json = serde_json::from_str(text).unwrap();
        assert_eq!(value, expected, "JSON shape round-trips");
    }
}

#[test]
fn all_four_marks_are_typed_variants() {
    for (mark, expected) in [
        ("bar", Mark::Bar),
        ("line", Mark::Line),
        ("area", Mark::Area),
        ("point", Mark::Point),
    ] {
        let spec = parse(&sample(BAR_ROWS(), mark, BAR_ENCODING()));
        assert_eq!(spec.mark, expected);
    }
}

#[test]
fn the_grammar_is_closed_against_unknown_keys_and_values() {
    for text in [
        // unknown top-level key
        r#"{"coordinate":"cartesian","data":{"rows":[]},"mark":"point","encoding":{"x":{"field":"a","scale":"linear"},"y":{"field":"a","scale":"linear"}},"title":"x"}"#,
        // unknown mark
        r#"{"coordinate":"cartesian","data":{"rows":[]},"mark":"pie","encoding":{"x":{"field":"a","scale":"linear"},"y":{"field":"a","scale":"linear"}}}"#,
        // unknown coordinate
        r#"{"coordinate":"spherical","data":{"rows":[]},"mark":"point","encoding":{"x":{"field":"a","scale":"linear"},"y":{"field":"a","scale":"linear"}}}"#,
        // unknown scale
        r#"{"coordinate":"cartesian","data":{"rows":[]},"mark":"point","encoding":{"x":{"field":"a","scale":"sqrt"},"y":{"field":"a","scale":"linear"}}}"#,
        // unknown key inside a channel
        r#"{"coordinate":"cartesian","data":{"rows":[]},"mark":"point","encoding":{"x":{"field":"a","scale":"linear","axis":"top"},"y":{"field":"a","scale":"linear"}}}"#,
        // unknown transform type
        r#"{"coordinate":"cartesian","data":{"rows":[]},"transforms":[{"type":"bin","field":"a"}],"mark":"point","encoding":{"x":{"field":"a","scale":"linear"},"y":{"field":"a","scale":"linear"}}}"#,
    ] {
        assert!(
            serde_json::from_str::<Spec>(text).is_err(),
            "must be refused: {text}"
        );
    }
}

#[test]
fn row_identity_and_scalar_fields_are_checked_with_paths() {
    let rows = json!([
        {"id": "", "fields": {"month": "Jan", "sales": 1}},
        {"id": "dup", "fields": {"month": "Jan", "sales": 1}},
        {"id": "dup", "fields": {"month": "Jan", "sales": 1}},
        {"id": "bad", "fields": {"month": ["nested"], "sales": 1}},
        {"id": "bad2", "fields": {"month": "Jan", "sales": 1}}
    ]);
    let found = assert_has(
        &sample(rows, "bar", BAR_ENCODING()),
        "data.rows[0].id",
        Code::EmptyRowId,
    );
    assert!(
        found
            .iter()
            .any(|d| d.path.to_string() == "data.rows[2].id" && d.code == Code::DuplicateRowId)
    );
    assert!(
        found
            .iter()
            .any(|d| d.path.to_string() == "data.rows[3].fields.month"
                && d.code == Code::RowFieldNotScalar)
    );
}

#[test]
fn row_fields_must_be_a_map() {
    let spec = parse(&sample(
        json!([
            {"id": "r1", "fields": ["not", "a", "map"]}
        ]),
        "bar",
        BAR_ENCODING(),
    ));
    let found = diagnostics(&spec);
    assert!(
        found
            .iter()
            .any(|d| d.path.to_string() == "data.rows[0].fields"
                && d.code == Code::RowFieldsNotMap),
        "{found:?}"
    );
}

#[test]
fn referenced_fields_must_exist_be_complete_and_non_null() {
    let rows = json!([
        {"id": "r1", "fields": {"month": "Jan", "sales": 12}},
        {"id": "r2", "fields": {"month": "Feb"}}
    ]);
    let found = assert_has(
        &sample(rows, "bar", BAR_ENCODING()),
        "encoding.y.field",
        Code::FieldMissingInRows,
    );
    assert!(found.iter().any(|d| d.code == Code::FieldMissingInRows));

    let rows = json!([
        {"id": "r1", "fields": {"month": "Jan", "sales": 12}},
        {"id": "r2", "fields": {"month": "Feb", "sales": null}}
    ]);
    assert_has(
        &sample(rows, "bar", BAR_ENCODING()),
        "encoding.y.field",
        Code::FieldHasNullValues,
    );

    let encoding = json!({
        "x": {"field": "month", "scale": "band"},
        "y": {"field": "nope", "scale": "linear"}
    });
    assert_has(
        &sample(BAR_ROWS(), "bar", encoding),
        "encoding.y.field",
        Code::UnknownField,
    );
}

#[test]
fn linear_scales_need_numeric_values() {
    let encoding = json!({
        "x": {"field": "month", "scale": "linear"},
        "y": {"field": "sales", "scale": "linear"}
    });
    assert_has(
        &sample(BAR_ROWS(), "point", encoding),
        "encoding.x.field",
        Code::ScaleRequiresNumeric,
    );
}

#[test]
fn channel_scale_compatibility_is_enforced() {
    let rows = json!([
        {"id": "r1", "fields": {"month": "Jan", "sales": 12, "region": "east"}}
    ]);

    let encoding = json!({
        "x": {"field": "month", "scale": "band"},
        "y": {"field": "sales", "scale": "linear"},
        "shape": {"field": "region", "scale": "linear"}
    });
    assert_has(
        &sample(rows.clone(), "point", encoding),
        "encoding.shape.scale",
        Code::ScaleNotAllowed,
    );

    let encoding = json!({
        "x": {"field": "month", "scale": "band"},
        "y": {"field": "sales", "scale": "linear"},
        "size": {"field": "sales", "scale": "band"}
    });
    assert_has(
        &sample(rows.clone(), "point", encoding),
        "encoding.size.scale",
        Code::ScaleNotAllowed,
    );

    let encoding = json!({
        "x": {"field": "month", "scale": "band"},
        "y": {"field": "sales", "scale": "linear"},
        "color": {"field": "region", "scale": "band"}
    });
    assert_ok(&sample(rows, "point", encoding));
}

#[test]
fn bar_requires_a_band_position_scale() {
    let rows = json!([
        {"id": "r1", "fields": {"x": 1, "y": 2}}
    ]);
    let encoding = json!({
        "x": {"field": "x", "scale": "linear"},
        "y": {"field": "y", "scale": "linear"}
    });
    assert_has(
        &sample(rows, "bar", encoding),
        "mark",
        Code::BarNeedsBandScale,
    );
}

#[test]
fn series_is_explicit_and_validated() {
    let text = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 12, "region": "east"}}
        ]},
        "series": {"field": "region"},
        "mark": "point",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    })
    .to_string();
    let spec = assert_ok(&text);
    assert!(spec.series.is_some());

    let text = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 12}}
        ]},
        "series": {"field": "region"},
        "mark": "point",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    })
    .to_string();
    assert_has(&text, "series.field", Code::UnknownField);
}

#[test]
fn aggregate_replaces_the_field_schema_for_later_steps() {
    // `region` disappears after aggregate; referencing it later is an unknown field.
    let text = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 12, "region": "east"}}
        ]},
        "transforms": [
            {
                "type": "aggregate",
                "group_by": ["month"],
                "ops": [{"op": "sum", "field": "sales", "as": "total"}]
            }
        ],
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "region", "scale": "band"}
        }
    })
    .to_string();
    assert_has(&text, "encoding.y.field", Code::UnknownField);

    // The output column is visible to a later transform.
    let text = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 12}}
        ]},
        "transforms": [
            {
                "type": "aggregate",
                "group_by": ["month"],
                "ops": [{"op": "sum", "field": "sales", "as": "total"}]
            },
            {"type": "sort", "keys": [{"field": "total", "order": "desc"}]},
            {"type": "filter", "predicate": {"op": "compare", "field": "total", "cmp": "gt", "value": 5}}
        ],
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "total", "scale": "linear"}
        }
    })
    .to_string();
    assert_ok(&text);
}

#[test]
fn transform_diagnostics_carry_paths() {
    let base = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 12}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    });

    let mut text = base.clone();
    text["transforms"] = json!([
        {"type": "filter", "predicate": {"op": "compare", "field": "nope", "cmp": "gt", "value": 1}}
    ]);
    assert_has(
        &text.to_string(),
        "transforms[0].predicate.field",
        Code::UnknownField,
    );

    let mut text = base.clone();
    text["transforms"] = json!([
        {"type": "filter", "predicate": {"op": "and", "clauses": []}}
    ]);
    assert_has(
        &text.to_string(),
        "transforms[0].predicate",
        Code::EmptyPredicateClauses,
    );

    let mut text = base.clone();
    text["transforms"] = json!([
        {"type": "filter", "predicate": {"op": "compare", "field": "sales", "cmp": "gt", "value": {"bad": 1}}}
    ]);
    assert_has(
        &text.to_string(),
        "transforms[0].predicate.value",
        Code::LiteralNotScalar,
    );

    let mut text = base.clone();
    text["transforms"] = json!([{"type": "sort", "keys": []}]);
    assert_has(&text.to_string(), "transforms[0].keys", Code::EmptySortKeys);

    let mut text = base.clone();
    text["transforms"] = json!([
        {"type": "smooth", "field": "nope"}
    ]);
    assert_has(&text.to_string(), "transforms[0].field", Code::UnknownField);

    let mut text = base.clone();
    text["transforms"] = json!([
        {"type": "aggregate", "group_by": ["month"], "ops": []}
    ]);
    assert_has(
        &text.to_string(),
        "transforms[0].ops",
        Code::EmptyAggregateOps,
    );

    let mut text = base.clone();
    text["transforms"] = json!([
        {"type": "aggregate", "group_by": ["month"], "ops": [{"op": "sum", "field": "month", "as": "m"}]}
    ]);
    assert_has(
        &text.to_string(),
        "transforms[0].ops[0].field",
        Code::AggregateRequiresNumeric,
    );

    let mut text = base.clone();
    text["transforms"] = json!([
        {"type": "aggregate", "group_by": ["month"], "ops": [
            {"op": "sum", "field": "sales", "as": "total"},
            {"op": "count", "as": "total"}
        ]}
    ]);
    assert_has(
        &text.to_string(),
        "transforms[0].ops[1].as",
        Code::DuplicateAggregateOutput,
    );

    let mut text = base.clone();
    text["transforms"] = json!([
        {"type": "aggregate", "group_by": ["month"], "ops": [{"op": "sum", "as": "total"}]}
    ]);
    assert_has(
        &text.to_string(),
        "transforms[0].ops[0]",
        Code::AggregateFieldRequired,
    );
}

#[test]
fn layout_transforms_check_the_position_scale() {
    let bar = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 12}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    });

    let mut text = bar.clone();
    text["transforms"] = json!([{"type": "stack", "axis": "x"}]);
    assert_has(
        &text.to_string(),
        "transforms[0].axis",
        Code::TransformAxisScale,
    );

    let mut text = bar.clone();
    text["transforms"] = json!([{"type": "stack", "axis": "y"}]);
    assert_ok(&text.to_string());

    let mut text = bar.clone();
    text["transforms"] = json!([{"type": "dodge", "axis": "x"}]);
    assert_ok(&text.to_string());

    let mut text = bar.clone();
    text["transforms"] = json!([{"type": "dodge", "axis": "y"}]);
    assert_has(
        &text.to_string(),
        "transforms[0].axis",
        Code::TransformAxisScale,
    );
}

#[test]
fn parse_errors_are_not_silently_dropped() {
    // Missing required encoding channel.
    let text = r#"{"coordinate":"cartesian","data":{"rows":[]},"mark":"point","encoding":{"x":{"field":"a","scale":"linear"}}}"#;
    assert!(serde_json::from_str::<Spec>(text).is_err());

    // Wrong enum spelling is refused, not normalised.
    let text = r#"{"coordinate":"cartesian","data":{"rows":[]},"transforms":[{"type":"filter","predicate":{"op":"compare","field":"a","cmp":"Gt","value":1}}],"mark":"point","encoding":{"x":{"field":"a","scale":"linear"},"y":{"field":"a","scale":"linear"}}}"#;
    assert!(serde_json::from_str::<Spec>(text).is_err());
}

#[test]
fn paths_render_as_jq_like_locations() {
    let path = Path::new()
        .field("transforms")
        .index(1)
        .field("predicate")
        .field("clauses")
        .index(0)
        .field("field");
    assert_eq!(path.to_string(), "transforms[1].predicate.clauses[0].field");
    assert_eq!(Path::new().to_string(), "spec");
    assert_eq!(Path::new().field("mark").to_string(), "mark");
}

#[test]
fn validation_errors_render_one_diagnostic_per_line() {
    let spec = parse(&sample(
        json!([
            {"id": "", "fields": {"month": "Jan", "sales": 12}}
        ]),
        "bar",
        BAR_ENCODING(),
    ));
    let errors = validate(&spec).unwrap_err();
    let text = errors.to_string();
    assert!(text.contains("data.rows[0].id"), "{text}");
    assert!(text.contains("empty_row_id"), "{text}");
}

#[cfg(feature = "schema")]
#[test]
fn json_schema_names_the_grammar() {
    let schema = fof::spec_schema();
    let value = serde_json::to_value(schema).unwrap();
    let text = value.to_string();
    assert!(value.get("properties").is_some(), "{text}");
    assert!(value.get("required").is_some(), "{text}");
    for needle in [
        "\"cartesian\"",
        "\"bar\"",
        "\"line\"",
        "\"area\"",
        "\"point\"",
        "\"linear\"",
        "\"band\"",
        "\"filter\"",
        "\"aggregate\"",
        "\"stack\"",
        "\"dodge\"",
        "\"smooth\"",
        "\"coordinate\"",
        "\"encoding\"",
        "\"transforms\"",
        "\"series\"",
    ] {
        assert!(text.contains(needle), "schema lacks {needle}: {text}");
    }
}
