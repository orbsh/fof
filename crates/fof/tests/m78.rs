//! M78 tests: `is_null`/`not_null` filter predicates.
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
            {"id": "a", "fields": {"month": "Jan", "sales": 10, "value": 1}},
            {"id": "b", "fields": {"month": "Feb", "sales": null, "value": 1}},
            {"id": "c", "fields": {"month": "Mar", "value": 1}},
            {"id": "d", "fields": {"month": "Apr", "sales": 20, "value": 1}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "transforms": [{"type": "filter", "predicate": predicate}]
    })
}

#[test]
fn is_null_and_not_null_filter_null_and_missing_rows() {
    let null_spec = parse(base_spec(json!({"op": "is_null", "field": "sales"})));
    assert_eq!(validate(&null_spec), Ok(()));
    let scene = build_scene_with(
        &null_spec,
        &null_spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["b", "c"]);

    let present_spec = parse(base_spec(json!({"op": "not_null", "field": "sales"})));
    assert_eq!(validate(&present_spec), Ok(()));
    let scene = build_scene_with(
        &present_spec,
        &present_spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "d"]);
}

#[test]
fn null_predicates_roundtrip_and_compose_with_boolean_clauses() {
    let is_null: Predicate = serde_json::from_str(r#"{"op":"is_null","field":"sales"}"#).unwrap();
    assert_eq!(
        is_null,
        Predicate::IsNull {
            field: "sales".into()
        }
    );
    assert_eq!(
        serde_json::to_value(&is_null).unwrap(),
        json!({"op": "is_null", "field": "sales"})
    );
    let not_null: Predicate = serde_json::from_str(r#"{"op":"not_null","field":"sales"}"#).unwrap();
    assert_eq!(
        not_null,
        Predicate::NotNull {
            field: "sales".into()
        }
    );

    let predicate = json!({
        "op": "or",
        "clauses": [
            {"op": "is_null", "field": "sales"},
            {"op": "compare", "field": "month", "cmp": "eq", "value": "Apr"}
        ]
    });
    let spec = parse(base_spec(predicate));
    assert_eq!(validate(&spec), Ok(()));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["b", "c", "d"]);
}

#[test]
fn null_predicate_validation_reports_unknown_and_empty_fields() {
    for (predicate, code, path) in [
        (
            json!({"op": "is_null", "field": "missing"}),
            Code::UnknownField,
            "transforms[0].predicate.field",
        ),
        (
            json!({"op": "not_null", "field": ""}),
            Code::EmptyFieldName,
            "transforms[0].predicate.field",
        ),
    ] {
        let spec = parse(base_spec(predicate));
        let diagnostics = validate(&spec).unwrap_err();
        assert!(
            diagnostics
                .iter()
                .any(|item| item.code == code && item.path.to_string() == path),
            "{diagnostics:?}"
        );
    }
}
