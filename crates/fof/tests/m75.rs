//! M75 tests: the `drop_null` data transform.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Code, Color, Datum, Margin, ReaderState, Spec, Style, Transform, View, build_scene_with,
    validate,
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

#[test]
fn drop_null_removes_null_and_missing_rows_and_preserves_order() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 10}},
            {"id": "b", "fields": {"month": "Feb", "sales": null}},
            {"id": "c", "fields": {"month": "Mar"}},
            {"id": "d", "fields": {"month": "Apr", "sales": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "drop_null", "fields": ["sales"]}]
    }));
    assert_eq!(validate(&spec), Ok(()));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(scene.readout.rows_in, 4);
    assert_eq!(scene.readout.rows_out, 2);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "d"]);
    assert_eq!(
        scene.rows[0].fields.get("sales"),
        Some(&Datum::Number(10.0))
    );
    assert_eq!(
        scene.rows[1].fields.get("sales"),
        Some(&Datum::Number(20.0))
    );
    let encoded = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(encoded, json!({"type": "drop_null", "fields": ["sales"]}));
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);
}

#[test]
fn drop_null_requires_all_fields_non_null_and_allows_later_aggregate() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "region": "east", "sales": 10}},
            {"id": "b", "fields": {"month": "Jan", "region": null, "sales": 20}},
            {"id": "c", "fields": {"month": "Jan", "region": "east", "sales": null}},
            {"id": "d", "fields": {"month": "Feb", "region": "west", "sales": 30}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "total", "scale": "linear"}
        },
        "transforms": [
            {"type": "drop_null", "fields": ["region", "sales"]},
            {"type": "aggregate", "group_by": ["month"], "ops": [
                {"op": "sum", "field": "sales", "as": "total"}
            ]}
        ]
    }));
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
    assert_eq!(ids, vec!["Jan", "Feb"]);
    assert_eq!(
        scene.rows[0].fields.get("total"),
        Some(&Datum::Number(10.0))
    );
    assert_eq!(
        scene.rows[1].fields.get("total"),
        Some(&Datum::Number(30.0))
    );
}

#[test]
fn drop_null_validation_reports_empty_duplicate_and_unknown_fields() {
    let cases = [
        (
            json!({"type": "drop_null", "fields": []}),
            Code::EmptyDropNullFields,
            "transforms[0].fields",
        ),
        (
            json!({"type": "drop_null", "fields": ["sales", "sales"]}),
            Code::DuplicateDropNullField,
            "transforms[0].fields[1]",
        ),
        (
            json!({"type": "drop_null", "fields": ["missing"]}),
            Code::UnknownField,
            "transforms[0].fields[0]",
        ),
    ];
    for (transform, code, path) in cases {
        let spec = parse(json!({
            "coordinate": "cartesian",
            "data": {"rows": [
                {"id": "a", "fields": {"month": "Jan", "sales": null}},
                {"id": "b", "fields": {"month": "Feb", "sales": 20}}
            ]},
            "mark": "bar",
            "encoding": {
                "x": {"field": "month", "scale": "band"},
                "y": {"field": "sales", "scale": "linear"}
            },
            "transforms": [transform]
        }));
        let diagnostics = validate(&spec).unwrap_err();
        assert!(
            diagnostics
                .iter()
                .any(|item| item.code == code && item.path.to_string() == path),
            "{diagnostics:?}"
        );
    }
}
