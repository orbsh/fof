//! PNG backend tests (feature `png`): rasterization, pixels, text and errors.
#![cfg(feature = "png")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, ColorScheme, Margin, PngError, Spec, Style, View, build_scene, to_png};
use serde_json::json;

fn style(background: Option<Color>) -> Style {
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

fn parse(text: &str) -> Spec {
    serde_json::from_str(text).unwrap()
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

fn mark_pixel() -> (u8, u8, u8, u8) {
    let color = ColorScheme::morandi().category_colors(["series"]).unwrap()["series"];
    (color.r, color.g, color.b, color.a)
}

fn blend_white(color: (u8, u8, u8, u8)) -> (u8, u8, u8, u8) {
    let a = f64::from(color.3) / 255.0;
    let channel = |value: u8| ((f64::from(value) * a + 255.0 * (1.0 - a)).round()) as u8;
    (channel(color.0), channel(color.1), channel(color.2), 255)
}

fn mark_fill_pixel() -> (u8, u8, u8, u8) {
    let (r, g, b, _) = mark_pixel();
    blend_white((r, g, b, 77))
}

fn pixel(pixmap: &tiny_skia::Pixmap, x: u32, y: u32) -> (u8, u8, u8, u8) {
    let color = pixmap.pixel(x, y).unwrap();
    (color.red(), color.green(), color.blue(), color.alpha())
}

#[test]
fn bar_example_rasterizes_background_bars_and_labels() {
    let spec = parse(include_str!("../../../examples/bar.json"));
    let scene = build_scene(&spec, &view(), &style(Some(Color::rgb(255, 255, 255)))).unwrap();
    let png = to_png(&scene, &font_data()).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");

    let decoded = tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (400, 300));
    // Background.
    assert_eq!(pixel(&decoded, 0, 0), (255, 255, 255, 255));
    // Inside the first bar: Jan band 58.25..206.75, y 100..260.
    assert_eq!(pixel(&decoded, 100, 150), mark_fill_pixel());
    // Inside the second bar: Feb band 223.25..371.75, y 20..260.
    assert_eq!(pixel(&decoded, 300, 150), mark_fill_pixel());
    // Above the second bar's top (y < 20) is background.
    assert_eq!(pixel(&decoded, 300, 5), (255, 255, 255, 255));

    // The "Jan" label sits below the x axis around (132.5, 275): some dark glyph pixels.
    let mut dark = 0;
    for y in 266..286 {
        for x in 100..165 {
            let (r, g, b, a) = pixel(&decoded, x, y);
            if a == 255 && r < 120 && g < 120 && b < 120 {
                dark += 1;
            }
        }
    }
    assert!(
        dark > 10,
        "expected text pixels for the x tick label, got {dark}"
    );

    // Encoding is deterministic.
    let again = to_png(&scene, &font_data()).unwrap();
    assert_eq!(png, again);
}

#[test]
fn transparent_background_keeps_alpha_zero() {
    let spec = parse(include_str!("../../../examples/bar.json"));
    let scene = build_scene(&spec, &view(), &style(None)).unwrap();
    let png = to_png(&scene, &font_data()).unwrap();
    let decoded = tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert_eq!(pixel(&decoded, 0, 0).3, 0);
}

#[test]
fn point_circle_and_area_polygon_rasterize() {
    let point: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"x": 1, "y": 10}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"}
        }
    }))
    .unwrap();
    let scene = build_scene(&point, &view(), &style(Some(Color::rgb(255, 255, 255)))).unwrap();
    let decoded = tiny_skia::Pixmap::decode_png(&to_png(&scene, &font_data()).unwrap()).unwrap();
    // x domain 1 expands to 0.5..1.5 -> 215; y domain 10 expands to 9.5..10.5 -> 140.
    assert_eq!(pixel(&decoded, 215, 140), mark_pixel());
    // Radius 4: just outside the circle is background.
    assert_eq!(pixel(&decoded, 215 + 8, 140), (255, 255, 255, 255));

    let area: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 1}},
            {"id": "r2", "fields": {"month": "Feb", "sales": 3}}
        ]},
        "mark": "line",
            "line": {"fill": true},
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    let scene = build_scene(&area, &view(), &style(Some(Color::rgb(255, 255, 255)))).unwrap();
    let decoded = tiny_skia::Pixmap::decode_png(&to_png(&scene, &font_data()).unwrap()).unwrap();
    // Inside the area under the Jan-Feb slope.
    assert_eq!(pixel(&decoded, 250, 200), mark_fill_pixel());
    // Above the slope is background.
    assert_eq!(pixel(&decoded, 250, 40), (255, 255, 255, 255));
}

#[test]
fn png_errors_are_explicit() {
    let spec = parse(include_str!("../../../examples/bar.json"));
    let scene = build_scene(&spec, &view(), &style(None)).unwrap();
    assert!(matches!(
        to_png(&scene, b"not a font"),
        Err(PngError::InvalidFont(_))
    ));

    let mut tiny = scene.clone();
    tiny.width = 0.0;
    assert!(matches!(
        to_png(&tiny, &font_data()),
        Err(PngError::InvalidSize(_))
    ));
}
