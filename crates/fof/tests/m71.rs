//! M71 tests: static SVG/PNG exports with wrapped horizontal legend layout.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Margin, ReaderState, Spec, Style, View, build_scene_with, to_png_with_legend_wrapped,
    to_png_with_legend_wrapped_scaled, to_svg, to_svg_with_legend, to_svg_with_legend_wrapped,
};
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

fn font_data() -> Vec<u8> {
    let path = match std::env::var("FOF_TEST_FONT") {
        Ok(path) => path,
        Err(_) => {
            let output = std::process::Command::new("fc-match")
                .args(["-f", "%{file}", "sans-serif"])
                .output()
                .unwrap();
            assert!(output.status.success(), "fc-match failed");
            String::from_utf8(output.stdout).unwrap()
        }
    };
    std::fs::read(path.trim()).unwrap()
}

fn series_scene() -> fof::Scene {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"month": "Jan", "sales": 10, "region": "A"}},
            {"id": "b1", "fields": {"month": "Jan", "sales": 20, "region": "B"}},
            {"id": "c1", "fields": {"month": "Jan", "sales": 15, "region": "C"}},
            {"id": "d1", "fields": {"month": "Jan", "sales": 25, "region": "D"}},
            {"id": "a2", "fields": {"month": "Feb", "sales": 12, "region": "A"}},
            {"id": "b2", "fields": {"month": "Feb", "sales": 22, "region": "B"}},
            {"id": "c2", "fields": {"month": "Feb", "sales": 18, "region": "C"}},
            {"id": "d2", "fields": {"month": "Feb", "sales": 28, "region": "D"}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "series": {"field": "region"}
    }))
    .unwrap();
    build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap()
}

#[test]
fn svg_with_wrapped_legend_places_rows_while_unwrapped_stays_single_row() {
    let scene = series_scene();
    let style = style();
    let wrapped = to_svg_with_legend_wrapped(&scene, &style, (0.0, 0.0), 60.0);
    assert!(
        wrapped.contains("<text x=\"18\" y=\"54\" font-size=\"12\""),
        "{wrapped}"
    );
    assert!(wrapped.contains(">C</text>"));
    assert!(wrapped.contains(">D</text>"));
    let plain = to_svg(&scene, &style);
    assert!(!plain.contains(">A</text>"));

    let single = to_svg_with_legend(
        &scene,
        &style,
        (0.0, 0.0),
        fof::LegendOrientation::Horizontal,
    );
    assert!(
        single.contains("<text x=\"133.92\" y=\"6\" font-size=\"12\""),
        "{single}"
    );
    assert!(single.contains(">D</text>"));
}

#[test]
fn png_with_wrapped_legend_paints_second_row_swatch() {
    let scene = series_scene();
    let style = style();
    let bytes = to_png_with_legend_wrapped(&scene, &style, &font_data(), (0.0, 0.0), 60.0).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let decoded = tiny_skia::Pixmap::decode_png(&bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (400, 300));
    // Row 2 entry starts at y=24 (row height 12 + gap 12); swatch is 12x12 at x=0..12.
    let swatch = decoded.pixel(6, 30).unwrap();
    let layout = scene.legend_layout_wrapped(&style, (0.0, 0.0), 60.0);
    let item = layout
        .iter()
        .find(|item| (item.swatch_y - 24.0).abs() < 1e-6)
        .unwrap();
    let expected = item.color.unwrap();
    assert_eq!(
        (swatch.red(), swatch.green(), swatch.blue(), swatch.alpha()),
        (expected.r, expected.g, expected.b, expected.a)
    );
}

#[test]
fn scaled_png_with_wrapped_legend_scales_layout_and_rejects_invalid_scale() {
    let scene = series_scene();
    let style = style();
    let bytes =
        to_png_with_legend_wrapped_scaled(&scene, &style, &font_data(), (0.0, 0.0), 60.0, 2.0)
            .unwrap();
    let decoded = tiny_skia::Pixmap::decode_png(&bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (800, 600));
    let swatch = decoded.pixel(12, 60).unwrap();
    let layout = scene.legend_layout_wrapped(&style, (0.0, 0.0), 60.0);
    let item = layout
        .iter()
        .find(|item| (item.swatch_y - 24.0).abs() < 1e-6)
        .unwrap();
    let expected = item.color.unwrap();
    assert_eq!(
        (swatch.red(), swatch.green(), swatch.blue(), swatch.alpha()),
        (expected.r, expected.g, expected.b, expected.a)
    );
    assert!(
        to_png_with_legend_wrapped_scaled(&scene, &style, &font_data(), (0.0, 0.0), 60.0, 0.0)
            .is_err()
    );
}
