//! M81 tests: `cummax`/`cummin` running extrema transforms.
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

fn series_rows() -> Value {
    json!([
        {"id": "a", "fields": {"month": "Jan", "region": "east", "sales": 10}},
        {"id": "b", "fields": {"month": "Jan", "region": "west", "sales": 30}},
        {"id": "c", "fields": {"month": "Feb", "region": "east", "sales": 25}},
        {"id": "d", "fields": {"month": "Feb", "region": "west", "sales": 15}},
        {"id": "e", "fields": {"month": "Mar", "region": "east", "sales": 20}},
        {"id": "f", "fields": {"month": "Mar", "region": "west", "sales": 40}}
    ])
}

#[test]
fn cummax_and_cummin_track_running_extremes_per_series() {
    let cummax = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": series_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "high", "scale": "linear"}
        },
        "series": {"field": "region"},
        "transforms": [{"type": "cummax", "field": "sales", "as": "high"}]
    }));
    assert_eq!(validate(&cummax), Ok(()));
    let scene = build_scene_with(
        &cummax,
        &cummax.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(
        values(&scene, "high"),
        vec![10.0, 30.0, 25.0, 30.0, 25.0, 40.0]
    );
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c", "d", "e", "f"]);
    let encoded: Transform =
        serde_json::from_value(json!({"type": "cummax", "field": "sales", "as": "high"})).unwrap();
    assert_eq!(encoded, cummax.transforms[0]);

    let cummin = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": series_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "low", "scale": "linear"}
        },
        "series": {"field": "region"},
        "transforms": [{"type": "cummin", "field": "sales", "as": "low"}]
    }));
    assert_eq!(validate(&cummin), Ok(()));
    let scene = build_scene_with(
        &cummin,
        &cummin.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(
        values(&scene, "low"),
        vec![10.0, 30.0, 10.0, 15.0, 10.0, 15.0]
    );
}

#[test]
fn cummax_without_series_tracks_whole_table_and_allows_in_place_output() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 10}},
            {"id": "b", "fields": {"month": "Feb", "sales": 30}},
            {"id": "c", "fields": {"month": "Mar", "sales": 20}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "cummax", "field": "sales", "as": "sales"}]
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
    assert_eq!(values(&scene, "sales"), vec![10.0, 30.0, 30.0]);
}

#[test]
fn cumulative_extreme_validation_reports_numeric_output_and_field_errors() {
    for transform in [
        json!({"type": "cummax", "field": "label", "as": "out"}),
        json!({"type": "cummin", "field": "label", "as": "out"}),
    ] {
        let spec = parse(json!({
            "coordinate": "cartesian",
            "data": {"rows": [
                {"id": "a", "fields": {"month": "Jan", "label": "x"}}
            ]},
            "mark": "line",
            "encoding": {
                "x": {"field": "month", "scale": "point"},
                "y": {"field": "out", "scale": "linear"}
            },
            "transforms": [transform]
        }));
        let diagnostics = validate(&spec).unwrap_err();
        assert!(
            diagnostics
                .iter()
                .any(|item| item.code == Code::CumulativeExtremeRequiresNumeric
                    && item.path.to_string() == "transforms[0].field"),
            "{diagnostics:?}"
        );
    }

    for (transform, code) in [
        (
            json!({"type": "cummax", "field": "sales", "as": ""}),
            Code::EmptyCumulativeExtremeOutput,
        ),
        (
            json!({"type": "cummin", "field": "sales", "as": "month"}),
            Code::DuplicateCumulativeExtremeOutput,
        ),
    ] {
        let spec = parse(json!({
            "coordinate": "cartesian",
            "data": {"rows": [
                {"id": "a", "fields": {"month": "Jan", "sales": 10}}
            ]},
            "mark": "line",
            "encoding": {
                "x": {"field": "month", "scale": "point"},
                "y": {"field": "sales", "scale": "linear"}
            },
            "transforms": [transform]
        }));
        let diagnostics = validate(&spec).unwrap_err();
        assert!(
            diagnostics.iter().any(|item| item.code == code),
            "{diagnostics:?}"
        );
    }
}
