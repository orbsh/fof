//! M38 tests: the `fold` data transform.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Code, Color, Datum, Margin, Spec, Style, Transform, View, build_scene, validate};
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

fn wide_spec(transforms: Value) -> Spec {
    parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"region": "east", "jan": 10, "feb": 12}},
            {"id": "b", "fields": {"region": "west", "jan": 14, "feb": 16}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": transforms
    }))
}

#[test]
fn fold_emits_one_row_per_field_in_field_order_preserving_dimensions() {
    let spec = wide_spec(json!([
        {"type": "fold", "fields": ["jan", "feb"], "key": "month", "value": "sales"}
    ]));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.readout.rows_in, 2);
    assert_eq!(scene.readout.rows_out, 4);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a:jan", "a:feb", "b:jan", "b:feb"]);
    let months: Vec<&str> = scene
        .rows
        .iter()
        .map(|row| match row.fields.get("month") {
            Some(Datum::Str(value)) => value.as_str(),
            other => panic!("unexpected month {other:?}"),
        })
        .collect();
    assert_eq!(months, vec!["jan", "feb", "jan", "feb"]);
    let sales: Vec<f64> = scene
        .rows
        .iter()
        .map(|row| match row.fields.get("sales") {
            Some(Datum::Number(value)) => *value,
            other => panic!("unexpected sales {other:?}"),
        })
        .collect();
    assert_eq!(sales, vec![10.0, 12.0, 14.0, 16.0]);
    assert_eq!(
        scene.rows[0].fields.get("region"),
        Some(&Datum::Str("east".to_string()))
    );
    assert!(!scene.rows[0].fields.contains_key("jan"));
    assert!(!scene.rows[0].fields.contains_key("feb"));
    assert_eq!(scene.rows[0].fields.len(), 3);
    assert_eq!(
        scene.accessible_table().columns,
        vec!["id", "month", "region", "sales"]
    );
    assert_eq!(scene.marks.len(), 4);
    let value = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(
        value,
        json!({"type": "fold", "fields": ["jan", "feb"], "key": "month", "value": "sales"})
    );
    let roundtrip: Transform = serde_json::from_value(value).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);
}

#[test]
fn fold_value_profile_feeds_numeric_aggregate_sum() {
    let mut spec = wide_spec(json!([
        {"type": "fold", "fields": ["jan", "feb"], "key": "month", "value": "sales"},
        {"type": "aggregate", "group_by": ["month"], "ops": [{"op": "sum", "field": "sales", "as": "total"}]}
    ]));
    spec.encoding.y.field = "total".to_string();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.readout.rows_out, 2);
    assert_eq!(scene.rows[0].id, "jan");
    assert_eq!(
        scene.rows[0].fields.get("total"),
        Some(&Datum::Number(24.0))
    );
    assert_eq!(scene.rows[1].id, "feb");
    assert_eq!(
        scene.rows[1].fields.get("total"),
        Some(&Datum::Number(28.0))
    );
}

#[test]
fn fold_numeric_time_and_mixed_profiles_keep_validation_meaning() {
    let numeric_spec = wide_spec(json!([
        {"type": "fold", "fields": ["jan", "feb"], "key": "month", "value": "sales"},
        {"type": "bin", "field": "sales", "step": 5, "as": "bucket"}
    ]));
    let scene = build_scene(&numeric_spec, &view(), &style()).unwrap();
    let buckets: Vec<f64> = scene
        .rows
        .iter()
        .map(|row| match row.fields.get("bucket") {
            Some(Datum::Number(value)) => *value,
            other => panic!("unexpected bucket {other:?}"),
        })
        .collect();
    assert_eq!(buckets, vec![10.0, 10.0, 10.0, 15.0]);

    let mixed = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"region": "east", "jan": 10, "feb": "twelve"}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [
            {"type": "fold", "fields": ["jan", "feb"], "key": "month", "value": "sales"}
        ]
    }));
    let errors = validate(&mixed).unwrap_err();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, Code::ScaleRequiresNumeric);
    assert_eq!(errors[0].path.to_string(), "encoding.y.field");
}

#[test]
fn fold_reuses_folded_field_names_but_rejects_surviving_collisions_and_bad_lists() {
    let reused = wide_spec(json!([
        {"type": "fold", "fields": ["jan", "feb"], "key": "jan", "value": "sales"}
    ]));
    let mut reused = reused;
    reused.encoding.x.field = "jan".to_string();
    let scene = build_scene(&reused, &view(), &style()).unwrap();
    assert_eq!(
        scene.rows[0].fields.get("jan"),
        Some(&Datum::Str("jan".to_string()))
    );

    let cases = [
        (
            json!({"type": "fold", "fields": [], "key": "month", "value": "sales"}),
            Code::EmptyFoldFields,
            "transforms[0].fields",
        ),
        (
            json!({"type": "fold", "fields": ["jan", "jan"], "key": "month", "value": "sales"}),
            Code::DuplicateFoldField,
            "transforms[0].fields[1]",
        ),
        (
            json!({"type": "fold", "fields": ["jan", "nope"], "key": "month", "value": "sales"}),
            Code::UnknownField,
            "transforms[0].fields[1]",
        ),
        (
            json!({"type": "fold", "fields": ["jan"], "key": "", "value": "sales"}),
            Code::EmptyFoldOutput,
            "transforms[0].key",
        ),
        (
            json!({"type": "fold", "fields": ["jan"], "key": "month", "value": ""}),
            Code::EmptyFoldOutput,
            "transforms[0].value",
        ),
        (
            json!({"type": "fold", "fields": ["jan", "feb"], "key": "region", "value": "sales"}),
            Code::FoldOutputCollision,
            "transforms[0].key",
        ),
        (
            json!({"type": "fold", "fields": ["jan", "feb"], "key": "month", "value": "region"}),
            Code::FoldOutputCollision,
            "transforms[0].value",
        ),
        (
            json!({"type": "fold", "fields": ["jan", "feb"], "key": "month", "value": "month"}),
            Code::FoldOutputCollision,
            "transforms[0].value",
        ),
    ];
    for (transform, code, path) in cases {
        let spec = parse(json!({
            "coordinate": "cartesian",
            "data": {"rows": [
                {"id": "a", "fields": {"region": "east", "jan": 10, "feb": 12}}
            ]},
            "mark": "bar",
            "encoding": {
                "x": {"field": "month", "scale": "band"},
                "y": {"field": "sales", "scale": "linear"}
            },
            "transforms": [transform]
        }));
        let errors = validate(&spec).unwrap_err();
        assert_eq!(errors[0].code, code, "diagnostics: {errors}");
        assert_eq!(errors[0].path.to_string(), path);
    }
}
