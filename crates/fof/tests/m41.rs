//! M41 tests: SVG export of the current scene (wasm `svg` binding over core `to_svg`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, ColorScheme, Margin, ReaderState, Spec, Style, View, build_scene, build_scene_with, to_svg};
use serde_json::json;

fn style() -> Style {
    Style {
        color_scheme: fof::ColorScheme::morandi(),
        font_family: "Test Sans".to_string(),
        font_size: 12.0,
        text_color: Color::rgb(20, 20, 20),
        axis_color: Color::rgb(100, 100, 100),
        axis_width: 1.0,
        tick_length: 4.0,
        label_gap: 5.0,
        stroke_width: 2.0,
        point_radius: 4.0,
        size_range: (3.0, 9.0),
        grid_color: None,
        grid_width: 1.0,
        donut_hole: 0.0,
        background: Some(Color::rgb(255, 255, 255)),
        selection_color: Some(Color::rgb(255, 0, 0)),
        hover_color: Some(Color::rgb(0, 255, 0)),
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

fn scheme_rgb(category: &str) -> String {
    let color = ColorScheme::morandi()
        .category_colors(["east", "west"])
        .unwrap()[category];
    format!("rgb({},{},{})", color.r, color.g, color.b)
}

fn line_spec() -> Spec {
    serde_json::from_str(include_str!("../../../examples/line-series.json")).unwrap()
}

#[test]
fn svg_contains_document_header_marks_axes_and_closes() {
    let spec = line_spec();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let svg = to_svg(&scene, &style());
    assert!(
        svg.starts_with(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"300\" viewBox=\"0 0 400 300\" font-family=\"Test Sans\">\n"
        ),
        "{svg}"
    );
    assert_eq!(svg.matches("<polyline").count(), 2, "{svg}");
    assert!(svg.matches("<line").count() > 0, "{svg}");
    assert!(svg.contains(">Jan</text>"), "{svg}");
    assert!(svg.contains(">Feb</text>"), "{svg}");
    assert!(svg.contains(&format!("stroke=\"{}\"", scheme_rgb("east"))), "{svg}");
    assert!(svg.contains(&format!("stroke=\"{}\"", scheme_rgb("west"))), "{svg}");
    assert!(svg.contains("<rect"), "{svg}");
    assert!(svg.ends_with("</svg>\n"), "{svg}");
}

#[test]
fn svg_reflects_selection_hover_and_hidden_series_state() {
    let spec = line_spec();
    let selected = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState {
            selection: vec!["a1".to_string()],
            hover: Some("a2".to_string()),
            ..ReaderState::default()
        },
        &view(),
        &style(),
    )
    .unwrap();
    let svg = to_svg(&selected, &style());
    assert_eq!(svg.matches("<polyline").count(), 2, "{svg}");
    assert!(svg.contains("stroke=\"rgb(255,0,0)\""), "{svg}");
    assert!(svg.contains("stroke=\"rgb(0,255,0)\""), "{svg}");

    let hidden = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState {
            hidden_series: vec!["west".to_string()],
            ..ReaderState::default()
        },
        &view(),
        &style(),
    )
    .unwrap();
    let svg = to_svg(&hidden, &style());
    assert_eq!(svg.matches("<polyline").count(), 1, "{svg}");
    assert!(svg.contains(&format!("stroke=\"{}\"", scheme_rgb("east"))), "{svg}");
    assert!(!svg.contains(&format!("stroke=\"{}\"", scheme_rgb("west"))), "{svg}");
}

#[test]
fn svg_escapes_markup_in_labels_and_font_family_attribute() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A & <B> \"C\"", "v": 5}},
            {"id": "r2", "fields": {"cat": "R&D <2>", "v": 8}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "v", "scale": "linear"}
        }
    }))
    .unwrap();
    let mut style = style();
    style.font_family = "Test \"Sans\" & <x>".to_string();
    let scene = build_scene(&spec, &view(), &style).unwrap();
    let svg = to_svg(&scene, &style);
    assert!(
        svg.contains("font-family=\"Test &quot;Sans&quot; &amp; &lt;x&gt;\""),
        "{svg}"
    );
    assert!(
        svg.contains(">A &amp; &lt;B&gt; &quot;C&quot;</text>"),
        "{svg}"
    );
    assert!(svg.contains(">R&amp;D &lt;2&gt;</text>"), "{svg}");
    assert!(svg.ends_with("</svg>\n"), "{svg}");
}
