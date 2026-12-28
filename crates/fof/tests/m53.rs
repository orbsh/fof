//! M53 tests: scaled PNG export (ADR 0059).
#![cfg(feature = "png")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, ColorScheme, Element, Geometry, Margin, PngError, ReaderState, Spec, Style, TextAnchor,
    View, build_scene_with, to_png, to_png_scaled, to_png_with_legend_scaled,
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
        background: Some(Color::rgb(255, 255, 255)),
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

fn bar_spec() -> Spec {
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 10}},
            {"id": "r2", "fields": {"month": "Feb", "sales": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap()
}

fn series_spec() -> Spec {
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 10, "region": "east"}},
            {"id": "b", "fields": {"month": "Jan", "sales": 14, "region": "west"}},
            {"id": "c", "fields": {"month": "Feb", "sales": 12, "region": "east"}},
            {"id": "d", "fields": {"month": "Feb", "sales": 16, "region": "west"}}
        ]},
        "series": {"field": "region"},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        }
    }))
    .unwrap()
}

fn blend_white(r: u8, g: u8, b: u8, a: u8) -> (u8, u8, u8, u8) {
    let alpha = f64::from(a) / 255.0;
    let channel = |value: u8| (f64::from(value) * alpha + 255.0 * (1.0 - alpha)).round() as u8;
    (channel(r), channel(g), channel(b), 255)
}

#[test]
fn scaled_png_doubles_dimensions_and_scales_paint() {
    let spec = bar_spec();
    let style = style();
    let scene =
        build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style).unwrap();
    let base = to_png(&scene, &font_data()).unwrap();
    let base_decoded = tiny_skia::Pixmap::decode_png(&base).unwrap();
    assert_eq!((base_decoded.width(), base_decoded.height()), (400, 300));

    let bytes = to_png_scaled(&scene, &font_data(), 2.0).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let decoded = tiny_skia::Pixmap::decode_png(&bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (800, 600));
    let (x, y, width, height) = match &scene.marks[0].geometry {
        Geometry::Rect {
            x,
            y,
            width,
            height,
        } => (*x, *y, *width, *height),
        other => panic!("expected bar rect, got {other:?}"),
    };
    let pixel = decoded
        .pixel(
            ((x + width / 2.0) * 2.0) as u32,
            ((y + height / 2.0) * 2.0) as u32,
        )
        .unwrap();
    let series = ColorScheme::morandi().category_colors(["series"]).unwrap()["series"];
    assert_eq!(
        (pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()),
        blend_white(series.r, series.g, series.b, (f64::from(series.a) * 0.3).round() as u8)
    );
    let corner = decoded.pixel(0, 0).unwrap();
    assert_eq!(
        (corner.red(), corner.green(), corner.blue(), corner.alpha()),
        (255, 255, 255, 255)
    );
}

#[test]
fn scaled_png_with_legend_scales_legend_and_rejects_invalid_scale() {
    let spec = series_spec();
    let style = style();
    let scene =
        build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style).unwrap();
    let bytes = to_png_with_legend_scaled(
        &scene,
        &style,
        &font_data(),
        (20.0, 10.0),
        fof::LegendOrientation::Horizontal,
        2.0,
    )
    .unwrap();
    let decoded = tiny_skia::Pixmap::decode_png(&bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (800, 600));
    let swatch = decoded.pixel(45, 25).unwrap();
    let east = ColorScheme::morandi().category_colors(["east", "west"]).unwrap()["east"];
    assert_eq!(
        (swatch.red(), swatch.green(), swatch.blue(), swatch.alpha()),
        (east.r, east.g, east.b, east.a)
    );
    for scale in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            to_png_scaled(&scene, &font_data(), scale),
            Err(PngError::InvalidSize(format!(
                "export scale {scale} must be a positive finite number"
            )))
        );
        assert_eq!(
            to_png_with_legend_scaled(
                &scene,
                &style,
                &font_data(),
                (20.0, 10.0),
                fof::LegendOrientation::Horizontal,
                scale,
            ),
            Err(PngError::InvalidSize(format!(
                "export scale {scale} must be a positive finite number"
            )))
        );
    }
}

#[test]
fn element_scaled_scales_geometry_strokes_and_text() {
    let blue = Color::rgb(10, 20, 30);
    let elements = [
        Element::Rect {
            x: 1.0,
            y: 2.0,
            width: 3.0,
            height: 4.0,
            fill: Some(blue),
            stroke: Some(blue),
            stroke_width: 0.5,
        },
        Element::Line {
            x1: 1.0,
            y1: 2.0,
            x2: 3.0,
            y2: 4.0,
            stroke: blue,
            stroke_width: 2.0,
        },
        Element::Polyline {
            points: vec![(1.0, 2.0), (3.0, 4.0)],
            stroke: blue,
            stroke_width: 2.0,
        },
        Element::Polygon {
            points: vec![(1.0, 2.0), (3.0, 4.0)],
            fill: blue,
        },
        Element::Circle {
            cx: 1.0,
            cy: 2.0,
            r: 3.0,
            fill: blue,
        },
        Element::Text {
            x: 1.0,
            y: 2.0,
            text: "label".to_string(),
            anchor: TextAnchor::Middle,
            size: 12.0,
            fill: blue,
        },
    ];
    let scaled: Vec<Element> = elements.iter().map(|e| e.scaled(2.0)).collect();
    assert_eq!(
        scaled[0],
        Element::Rect {
            x: 2.0,
            y: 4.0,
            width: 6.0,
            height: 8.0,
            fill: Some(blue),
            stroke: Some(blue),
            stroke_width: 1.0,
        }
    );
    assert_eq!(
        scaled[1],
        Element::Line {
            x1: 2.0,
            y1: 4.0,
            x2: 6.0,
            y2: 8.0,
            stroke: blue,
            stroke_width: 4.0,
        }
    );
    assert_eq!(
        scaled[2],
        Element::Polyline {
            points: vec![(2.0, 4.0), (6.0, 8.0)],
            stroke: blue,
            stroke_width: 4.0,
        }
    );
    assert_eq!(
        scaled[3],
        Element::Polygon {
            points: vec![(2.0, 4.0), (6.0, 8.0)],
            fill: blue,
        }
    );
    assert_eq!(
        scaled[4],
        Element::Circle {
            cx: 2.0,
            cy: 4.0,
            r: 6.0,
            fill: blue,
        }
    );
    assert_eq!(
        scaled[5],
        Element::Text {
            x: 2.0,
            y: 4.0,
            text: "label".to_string(),
            anchor: TextAnchor::Middle,
            size: 24.0,
            fill: blue,
        }
    );
}
