//! M26 tests: cross-mark scene morphing (renderable frames).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Element, Geometry, Margin, Mark, Scene, SceneError, Spec, Style, TextAnchor, View,
    build_scene,
};
use serde_json::json;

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

fn spec(mark: &str) -> Spec {
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"cat": "A", "value": 0}},
            {"id": "b", "fields": {"cat": "B", "value": 20}}
        ]},
        "mark": mark,
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
    .unwrap()
}

fn build(mark: &str) -> Scene {
    build_scene(&spec(mark), &view(), &style()).unwrap()
}

#[test]
fn bar_to_point_scene_morphs_every_mark_and_element() {
    let bar = build("bar");
    let point = build("point");
    assert_eq!(bar.marks.len(), point.marks.len());
    assert_eq!(bar.elements.len(), point.elements.len());
    let halfway = bar.morph(&point, 0.5).unwrap();
    assert_eq!(halfway.marks.len(), bar.marks.len());
    assert_eq!(halfway.elements.len(), bar.elements.len());
    assert_eq!(halfway.encoding, point.encoding);
    for (index, mark) in halfway.marks.iter().enumerate() {
        assert_eq!(mark.mark, Mark::Point);
        assert_eq!(mark.rows, point.marks[index].rows);
        assert_eq!(
            mark.geometry,
            bar.marks[index]
                .geometry
                .morph(&point.marks[index].geometry, 0.5)
        );
        assert!(matches!(mark.geometry, Geometry::Polygon { .. }));
    }
    for (index, element) in halfway.elements.iter().enumerate() {
        assert_eq!(
            element,
            &bar.elements[index].morph(&point.elements[index], 0.5)
        );
    }
}

#[test]
fn scene_morph_endpoints_report_error_paths_for_mismatched_shapes() {
    let bar = build("bar");
    let line = build("line");
    let err = bar.morph(&line, 0.5).unwrap_err();
    assert!(
        matches!(err, SceneError::Render { ref path, .. } if path.to_string() == "morph.marks")
    );

    let mut other = bar.clone();
    other.width = 500.0;
    let err = bar.morph(&other, 0.5).unwrap_err();
    assert!(matches!(err, SceneError::Render { ref path, .. } if path.to_string() == "morph"));

    let mut other = bar.clone();
    other.elements.pop();
    let err = bar.morph(&other, 0.5).unwrap_err();
    assert!(
        matches!(err, SceneError::Render { ref path, .. } if path.to_string() == "morph.elements")
    );
}

#[test]
fn element_morph_interpolates_same_kinds_and_converts_cross_kinds() {
    let rect = Element::Rect {
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 20.0,
        fill: Some(Color::rgb(1, 2, 3)),
        stroke: None,
        stroke_width: 0.0,
    };
    let rect_to = Element::Rect {
        x: 10.0,
        y: 20.0,
        width: 30.0,
        height: 40.0,
        fill: Some(Color::rgb(4, 5, 6)),
        stroke: None,
        stroke_width: 0.0,
    };
    match rect.morph(&rect_to, 0.5) {
        Element::Rect {
            x,
            y,
            width,
            height,
            fill,
            ..
        } => {
            assert_eq!((x, y, width, height), (5.0, 10.0, 20.0, 30.0));
            assert_eq!(fill, Some(Color::rgb(4, 5, 6)));
        }
        other => panic!("expected rect, got {other:?}"),
    }
    let circle = Element::Circle {
        cx: 5.0,
        cy: 5.0,
        r: 2.0,
        fill: Color::rgb(9, 9, 9),
    };
    let morphed = rect.morph(&circle, 0.5);
    match morphed {
        Element::Polygon { points, fill } => {
            assert_eq!(points.len(), 32);
            assert_eq!(fill, Color::rgb(9, 9, 9));
        }
        other => panic!("expected polygon, got {other:?}"),
    }
    let text = Element::Text {
        x: 0.0,
        y: 0.0,
        text: "a".to_string(),
        anchor: TextAnchor::Start,
        size: 10.0,
        fill: Color::rgb(0, 0, 0),
    };
    let text_to = Element::Text {
        x: 10.0,
        y: 4.0,
        text: "b".to_string(),
        anchor: TextAnchor::End,
        size: 12.0,
        fill: Color::rgb(255, 0, 0),
    };
    assert_eq!(
        text.morph(&text_to, 0.5),
        Element::Text {
            x: 5.0,
            y: 2.0,
            text: "b".to_string(),
            anchor: TextAnchor::End,
            size: 12.0,
            fill: Color::rgb(255, 0, 0),
        }
    );
}

#[test]
fn scene_morph_of_identical_scenes_keeps_marks_and_elements() {
    let bar = build("bar");
    let morphed = bar.morph(&bar, 0.5).unwrap();
    assert_eq!(morphed.marks, bar.marks);
    assert_eq!(morphed.elements, bar.elements);
    assert_eq!(morphed.rows, bar.rows);
    assert_eq!(morphed.scales, bar.scales);
}
