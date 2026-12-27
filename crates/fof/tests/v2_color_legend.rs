//! v2 discrete colour legend without a declared series field.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{ColorScheme, ReaderState};
use serde_json::json;

fn view() -> fof::View {
    fof::View {
        width: 320.0,
        height: 200.0,
        margin: fof::Margin {
            top: 10.0,
            right: 10.0,
            bottom: 20.0,
            left: 30.0,
        },
    }
}

fn style(scheme: ColorScheme) -> fof::Style {
    fof::Style {
        font_family: "Test Sans".to_string(),
        font_size: 12.0,
        text_color: fof::Color::rgb(20, 20, 20),
        axis_color: fof::Color::rgb(100, 100, 100),
        axis_width: 1.0,
        tick_length: 4.0,
        label_gap: 5.0,
        series_colors: vec![fof::Color::rgb(30, 80, 200)],
        stroke_width: 2.0,
        point_radius: 4.0,
        size_range: (3.0, 9.0),
        grid_color: None,
        grid_width: 1.0,
        donut_hole: 0.0,
        sequential_colors: None,
        background: None,
        selection_color: None,
        hover_color: None,
        focus_color: None,
        color_scheme: Some(scheme),
    }
}

#[test]
fn discrete_color_channel_gets_legend_and_visibility_without_series() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"dept": "A", "sales": 10}},
            {"id": "b", "fields": {"dept": "B", "sales": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "dept", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "dept", "scale": "band"}
        }
    }))
    .unwrap();
    let scheme = ColorScheme::morandi();
    let expected = scheme.category_colors(["A", "B"]).unwrap();
    let paint = style(scheme);
    let scene = fof::build_scene(&spec, &view(), &paint).unwrap();
    assert_eq!(scene.controls.legend.len(), 2);
    for label in ["A", "B"] {
        let entry = scene
            .controls
            .legend
            .iter()
            .find(|entry| entry.series == label)
            .unwrap();
        assert_eq!(entry.color, Some(expected[label]));
        assert!(!entry.hidden);
    }
    let state = ReaderState {
        hidden_series: vec!["A".to_string()],
        ..ReaderState::default()
    };
    let hidden = fof::build_scene_with(&spec, &spec.data, &state, &view(), &paint).unwrap();
    assert_eq!(hidden.marks.len(), 1);
    let model = hidden
        .controls
        .legend
        .iter()
        .find(|entry| entry.series == "A")
        .unwrap();
    assert!(model.hidden);
    assert_eq!(model.color, Some(expected["A"]));
    let visible = hidden
        .controls
        .legend
        .iter()
        .find(|entry| entry.series == "B")
        .unwrap();
    assert!(!visible.hidden);
    assert_eq!(visible.color, Some(expected["B"]));
}
