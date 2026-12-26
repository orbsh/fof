//! M59 tests: mark hit testing order and resolution (wasm mark_hit/mark_hits exports).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, Geometry, Margin, ReaderState, Spec, Style, View, build_scene_with};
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

fn point_center(scene: &fof::Scene, mark: usize) -> (f64, f64) {
    match &scene.marks[mark].geometry {
        Geometry::Circle { cx, cy, .. } => (*cx, *cy),
        other => panic!("unexpected geometry {other:?}"),
    }
}

#[test]
fn hit_test_all_returns_overlapping_marks_in_draw_order() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"x": 1, "y": 2, "group": "east"}},
            {"id": "b", "fields": {"x": 1, "y": 2, "group": "west"}}
        ]},
        "series": {"field": "group"},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"},
            "color": {"field": "group", "scale": "band"}
        }
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(scene.marks.len(), 2);
    let (x, y) = point_center(&scene, 0);
    let (other_x, other_y) = point_center(&scene, 1);
    assert!((x - other_x).abs() < 1e-9 && (y - other_y).abs() < 1e-9);
    let hits = scene.hit_test_all(x, y, 0.5);
    assert_eq!(
        hits.iter().map(|hit| hit.mark).collect::<Vec<_>>(),
        vec![0, 1]
    );
    assert_eq!(hits[0].row, "a");
    assert_eq!(hits[0].series.as_deref(), Some("east"));
    assert_eq!(hits[1].row, "b");
    assert_eq!(hits[1].series.as_deref(), Some("west"));
    let topmost = scene.hit_test(x, y, 0.5).unwrap();
    assert_eq!(topmost.mark, 1);
    assert_eq!(topmost.row, "b");
}

#[test]
fn hit_test_honors_explicit_tolerance_and_returns_none_off_the_mark() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"x": 1, "y": 2}}]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"}
        }
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    let (x, y) = point_center(&scene, 0);
    assert!(scene.hit_test(x + 5.5, y, 0.5).is_none());
    let widened = scene.hit_test(x + 5.5, y, 2.0).unwrap();
    assert_eq!(widened.row, "a");
    assert!(scene.hit_test(x + 50.0, y, 2.0).is_none());
}
