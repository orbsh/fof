//! M45 tests: PNG export surface (wasm `png(id, fontData)` over core `to_png`).
#![cfg(feature = "png")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Geometry, Margin, PngError, ReaderState, Spec, Style, View, build_scene_with, to_png,
};
use serde_json::json;

fn style(background: Option<Color>, focus_color: Option<Color>) -> Style {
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
        background,
        selection_color: None,
        hover_color: None,
        focus_color,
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

fn blend_white(r: u8, g: u8, b: u8, a: u8) -> (u8, u8, u8, u8) {
    let alpha = f64::from(a) / 255.0;
    let channel = |value: u8| (f64::from(value) * alpha + 255.0 * (1.0 - alpha)).round() as u8;
    (channel(r), channel(g), channel(b), 255)
}

fn spec() -> Spec {
    serde_json::from_str(include_str!("../../../examples/line-series.json")).unwrap()
}

#[test]
fn to_png_emits_png_signature_and_ihdr_dimensions() {
    let spec = spec();
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(Some(Color::rgb(255, 255, 255)), None),
    )
    .unwrap();
    let bytes = to_png(&scene, &font_data()).unwrap();
    assert!(bytes.len() > 64, "{}", bytes.len());
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&bytes[12..16], b"IHDR");
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    assert_eq!((width, height), (400, 300));
    let decoded = tiny_skia::Pixmap::decode_png(&bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (400, 300));
}

#[test]
fn to_png_reports_invalid_font_and_paints_focus_color_pixels() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 10}}
        ]},
        "interaction": {"hover": true},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    let style = style(
        Some(Color::rgb(255, 255, 255)),
        Some(Color::rgb(0, 128, 255)),
    );
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState {
            focus: Some("r1".to_string()),
            ..ReaderState::default()
        },
        &view(),
        &style,
    )
    .unwrap();
    let (x, y, width, height) = match &scene.marks[0].geometry {
        Geometry::Rect {
            x,
            y,
            width,
            height,
        } => (*x, *y, *width, *height),
        other => panic!("expected bar rect, got {other:?}"),
    };
    let bytes = to_png(&scene, &font_data()).unwrap();
    let decoded = tiny_skia::Pixmap::decode_png(&bytes).unwrap();
    let px = (x + width / 2.0) as u32;
    let py = (y + height / 2.0) as u32;
    let pixel = decoded.pixel(px, py).unwrap();
    assert_eq!(
        (pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()),
        blend_white(0, 128, 255, 77)
    );

    let error = to_png(&scene, b"not a font").unwrap_err();
    assert!(matches!(error, PngError::InvalidFont(_)), "{error:?}");
    assert!(error.to_string().contains("invalid font"), "{error}");
}
