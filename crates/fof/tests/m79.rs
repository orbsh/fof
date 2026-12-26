//! M79 tests: the `sample` data transform.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Code, Color, Margin, ReaderState, Spec, Style, Transform, View, build_scene_with, validate,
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

fn five_rows() -> Value {
    json!([
        {"id": "a", "fields": {"month": "Jan", "sales": 10}},
        {"id": "b", "fields": {"month": "Feb", "sales": 20}},
        {"id": "c", "fields": {"month": "Mar", "sales": 30}},
        {"id": "d", "fields": {"month": "Apr", "sales": 40}},
        {"id": "e", "fields": {"month": "May", "sales": 50}}
    ])
}

#[test]
fn sample_keeps_every_nth_row_and_preserves_identity() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": five_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "sample", "stride": 2}]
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
    assert_eq!(scene.readout.rows_in, 5);
    assert_eq!(scene.readout.rows_out, 3);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "c", "e"]);
    assert_eq!(
        scene.rows[1].fields.get("month").map(|d| d.label()),
        Some("Mar".into())
    );
    let encoded = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(encoded, json!({"type": "sample", "stride": 2}));
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);
}

#[test]
fn sample_stride_one_and_stride_beyond_length() {
    let base = json!({
        "coordinate": "cartesian",
        "data": {"rows": five_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        }
    });
    let one = parse({
        let mut value = base.clone();
        value["transforms"] = json!([{"type": "sample", "stride": 1}]);
        value
    });
    assert_eq!(validate(&one), Ok(()));
    let one_scene =
        build_scene_with(&one, &one.data, &ReaderState::default(), &view(), &style()).unwrap();
    assert_eq!(
        one_scene
            .rows
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "b", "c", "d", "e"]
    );

    let big = parse({
        let mut value = base;
        value["transforms"] = json!([{"type": "sample", "stride": 10}]);
        value
    });
    assert_eq!(validate(&big), Ok(()));
    let big_scene =
        build_scene_with(&big, &big.data, &ReaderState::default(), &view(), &style()).unwrap();
    assert_eq!(big_scene.rows.len(), 1);
    assert_eq!(big_scene.rows[0].id, "a");
}

#[test]
fn sample_validation_rejects_zero_stride() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": five_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "sample", "stride": 0}]
    }));
    let diagnostics = validate(&spec).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::InvalidSampleStride
                && item.path.to_string() == "transforms[0].stride"),
        "{diagnostics:?}"
    );
}
