//! M87 tests: the `in` filter predicate.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Code, Color, Margin, Predicate, ReaderState, Spec, Style, View, build_scene_with, validate,
};
use serde_json::{Value, json};

fn style() -> Style {
    Style {
        color_scheme: None,
        font_family: "Test Sans".to_string(),
        font_size: 12.0,
        text_color: Color::rgb(20, 20, 20),
        axis_color: Color::rgb(100, 100, 100),
        axis_width: 1.0,
        tick_length: 4.0,
        label_gap: 5.0,
        series_colors: vec![Color::rgb(30, 80, 200), Color::rgb(200, 80, 30)],
        sequential_colors: None,
        stroke_width: 2.0,
        point_radius: 4.0,
        size_range: (3.0, 9.0),
        grid_color: None,
        grid_width: 1.0,
        donut_hole: 0.0,
        background: None,
        selection_color: None,
        hover_color: None,
        focus_color: None,
    }
}

fn view() -> View {
    View {
        width: 400.0,
        height: 300.0,
        margin: Margin {
            top: 20.0,
            right: 20.0,
            bottom: 40.0,
            left: 50.0,
        },
    }
}

fn parse(value: Value) -> Spec {
    serde_json::from_value(value).unwrap()
}

fn base_spec(predicate: Value) -> Value {
    json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "region": "east", "sales": 10, "value": 1}},
            {"id": "b", "fields": {"month": "Feb", "region": "west", "sales": 20, "value": 1}},
            {"id": "c", "fields": {"month": "Mar", "region": "north", "sales": 30, "value": 1}},
            {"id": "d", "fields": {"month": "Apr", "region": "east", "sales": 10, "value": 1}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "transforms": [{"type": "filter", "predicate": predicate}]
    })
}

fn ids(spec: &Spec) -> Vec<String> {
    let scene =
        build_scene_with(spec, &spec.data, &ReaderState::default(), &view(), &style()).unwrap();
    scene.rows.into_iter().map(|row| row.id).collect()
}

#[test]
fn in_predicate_matches_listed_scalar_values() {
    let spec = parse(base_spec(json!({
        "op": "in",
        "field": "region",
        "values": ["east", "north"]
    })));
    assert_eq!(validate(&spec), Ok(()));
    assert_eq!(ids(&spec), vec!["a", "c", "d"]);

    let numeric = parse(base_spec(json!({
        "op": "in",
        "field": "sales",
        "values": [10, 30]
    })));
    assert_eq!(validate(&numeric), Ok(()));
    assert_eq!(ids(&numeric), vec!["a", "c", "d"]);
}

#[test]
fn in_predicate_roundtrip_and_boolean_composition() {
    let predicate: Predicate =
        serde_json::from_str(r#"{"op":"in","field":"region","values":["east","north"]}"#).unwrap();
    assert_eq!(
        serde_json::to_value(&predicate).unwrap(),
        json!({"op": "in", "field": "region", "values": ["east", "north"]})
    );

    let complement = parse(base_spec(json!({
        "op": "not",
        "clause": {"op": "in", "field": "region", "values": ["east", "north"]}
    })));
    assert_eq!(validate(&complement), Ok(()));
    assert_eq!(ids(&complement), vec!["b"]);

    let combined = parse(base_spec(json!({
        "op": "and",
        "clauses": [
            {"op": "in", "field": "region", "values": ["east", "west"]},
            {"op": "compare", "field": "sales", "cmp": "gt", "value": 10}
        ]
    })));
    assert_eq!(validate(&combined), Ok(()));
    assert_eq!(ids(&combined), vec!["b"]);
}

#[test]
fn in_predicate_validation_reports_values_and_field_errors() {
    let empty = parse(base_spec(json!({
        "op": "in",
        "field": "region",
        "values": []
    })));
    let diagnostics = validate(&empty).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::EmptyPredicateValues
                && item.path.to_string() == "transforms[0].predicate.values"),
        "{diagnostics:?}"
    );

    let bad_value = parse(base_spec(json!({
        "op": "in",
        "field": "region",
        "values": ["east", null]
    })));
    let diagnostics = validate(&bad_value).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::LiteralNotScalar
                && item.path.to_string() == "transforms[0].predicate.values[1]"),
        "{diagnostics:?}"
    );

    let unknown = parse(base_spec(json!({
        "op": "in",
        "field": "missing",
        "values": ["east"]
    })));
    let diagnostics = validate(&unknown).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::UnknownField
                && item.path.to_string() == "transforms[0].predicate.field"),
        "{diagnostics:?}"
    );
}
