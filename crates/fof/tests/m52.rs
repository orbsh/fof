//! M52 tests: the `rank` data transform.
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

fn values(scene: &fof::Scene, field: &str) -> Vec<f64> {
    scene
        .rows
        .iter()
        .map(|row| match row.fields.get(field) {
            Some(Datum::Number(value)) => *value,
            other => panic!("unexpected {field} {other:?}"),
        })
        .collect()
}

#[test]
fn rank_orders_per_group_descending_and_preserves_rows() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"region": "east", "sales": 10}},
            {"id": "b", "fields": {"region": "east", "sales": 30}},
            {"id": "c", "fields": {"region": "east", "sales": 20}},
            {"id": "d", "fields": {"region": "west", "sales": 50}},
            {"id": "e", "fields": {"region": "west", "sales": 40}}
        ]},
        "series": {"field": "region"},
        "mark": "bar",
        "encoding": {
            "x": {"field": "rank", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        },
        "transforms": [{
            "type": "rank",
            "field": "sales",
            "order": "desc",
            "group_by": ["region"],
            "as": "rank"
        }]
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(scene.readout.rows_in, 5);
    assert_eq!(scene.readout.rows_out, 5);
    assert_eq!(values(&scene, "rank"), vec![3.0, 1.0, 2.0, 1.0, 2.0]);
    assert_eq!(values(&scene, "sales"), vec![10.0, 30.0, 20.0, 50.0, 40.0]);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c", "d", "e"]);
    assert_eq!(
        scene.accessible_table().columns,
        vec!["id", "region", "rank", "sales"]
    );
    let encoded = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(
        encoded,
        json!({
            "type": "rank",
            "field": "sales",
            "order": "desc",
            "group_by": ["region"],
            "as": "rank"
        })
    );
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);
}

#[test]
fn rank_ascending_breaks_ties_by_row_order_and_overwrites_in_place() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 5}},
            {"id": "b", "fields": {"month": "B", "sales": 5}},
            {"id": "c", "fields": {"month": "C", "sales": 1}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "rank", "field": "sales", "order": "asc", "group_by": [], "as": "sales"}]
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(values(&scene, "sales"), vec![2.0, 3.0, 1.0]);
    assert_eq!(scene.rows[0].fields.len(), 2);
}

#[test]
fn rank_rejects_non_numeric_values_and_unknown_group_fields() {
    let non_numeric = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 5}},
            {"id": "b", "fields": {"month": "B", "sales": 10}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "rank", "field": "month", "order": "asc", "group_by": [], "as": "rank"}]
    }));
    let diagnostics = validate(&non_numeric).unwrap_err();
    assert!(
        diagnostics.iter().any(|item| {
            item.code == Code::RankRequiresNumeric && item.path.to_string() == "transforms[0].field"
        }),
        "{diagnostics:?}"
    );

    let missing_group = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "A", "sales": 5}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "rank", "field": "sales", "order": "asc", "group_by": ["region"], "as": "rank"}]
    }));
    let diagnostics = validate(&missing_group).unwrap_err();
    assert!(
        diagnostics.iter().any(|item| {
            item.code == Code::UnknownField && item.path.to_string() == "transforms[0].group_by[0]"
        }),
        "{diagnostics:?}"
    );
}

#[test]
fn rank_validation_reports_output_collision_and_missing_errors() {
    let cases = [
        (
            json!({"type": "rank", "field": "sales", "order": "asc", "group_by": [], "as": ""}),
            Code::EmptyRankOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "rank", "field": "sales", "order": "asc", "group_by": [], "as": "month"}),
            Code::DuplicateRankOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "rank", "field": "nope", "order": "asc", "group_by": [], "as": "rank"}),
            Code::UnknownField,
            "transforms[0].field",
        ),
    ];
    for (transform, code, path) in cases {
        let spec = parse(json!({
            "coordinate": "cartesian",
            "data": {"rows": [
                {"id": "a", "fields": {"month": "A", "sales": 10}},
                {"id": "b", "fields": {"month": "B", "sales": 20}}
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
