//! M50 tests: static export with legend paint elements (ADR 0056).
#![cfg(feature = "png")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, ColorScheme, Element, LegendOrientation, Margin, PngError, ReaderState, Spec, Style,
    TextAnchor, View, build_scene_with, to_png_with_legend, to_svg, to_svg_with_legend,
};
use serde_json::json;

fn style() -> Style {
    Style {
        color_scheme: fof::ColorScheme::morandi(),
        font_family: "Test Sans".to_string(),
        font_size: 12.0,
        text_color: Color::rgb(20, 20, 20),
        axis_color: Color::rgb(100, 100, 100),
        axis_width: 1.5,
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

fn spec() -> Spec {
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

#[test]
fn legend_elements_match_layout_and_visible_style() {
    let spec = spec();
    let style = style();
    let scene =
        build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style).unwrap();
    let origin = (20.0, 10.0);
    let layout = scene.legend_layout(&style, origin, LegendOrientation::Horizontal);
    let elements = scene.legend_elements(&style, origin, LegendOrientation::Horizontal);
    assert_eq!(layout.len(), 2);
    assert_eq!(elements.len(), 4);
    for (item, pair) in layout.iter().zip(elements.chunks(2)) {
        match &pair[0] {
            Element::Rect {
                x,
                y,
                width,
                height,
                fill,
                stroke,
                stroke_width,
            } => {
                assert_eq!((*x, *y), (item.swatch_x, item.swatch_y));
                assert_eq!((*width, *height), (item.swatch_size, item.swatch_size));
                assert_eq!(*fill, Some(item.color.unwrap()));
                assert_eq!(*stroke, None);
                assert_eq!(*stroke_width, 0.0);
            }
            other => panic!("expected swatch rect, got {other:?}"),
        }
        match &pair[1] {
            Element::Text {
                x,
                y,
                text,
                anchor,
                size,
                fill,
            } => {
                assert_eq!(text, &item.series);
                assert_eq!(*anchor, TextAnchor::Start);
                assert_eq!(*size, style.font_size);
                assert_eq!(*fill, style.text_color);
                assert!(
                    (*x - (item.swatch_x + item.swatch_size + style.font_size * 0.5)).abs() < 1e-9
                );
                assert!((*y - (item.y + item.height / 2.0)).abs() < 1e-9);
            }
            other => panic!("expected label text, got {other:?}"),
        }
    }
    assert_eq!(
        elements[0],
        Element::Rect {
            x: 20.0,
            y: 10.0,
            width: 12.0,
            height: 12.0,
            fill: Some(ColorScheme::morandi().category_colors(["east", "west"]).unwrap()["east"]),
            stroke: None,
            stroke_width: 0.0,
        }
    );
}

#[test]
fn legend_elements_style_hidden_entries_and_vertical_layout() {
    let spec = spec();
    let style = style();
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState {
            hidden_series: vec!["west".to_string()],
            ..ReaderState::default()
        },
        &view(),
        &style,
    )
    .unwrap();
    let layout = scene.legend_layout(&style, (5.0, 8.0), LegendOrientation::Vertical);
    let elements = scene.legend_elements(&style, (5.0, 8.0), LegendOrientation::Vertical);
    assert!(layout[1].y > layout[0].y);
    match &elements[2] {
        Element::Rect {
            fill,
            stroke,
            stroke_width,
            ..
        } => {
            assert_eq!(*fill, None);
            assert_eq!(*stroke, Some(style.axis_color));
            assert_eq!(*stroke_width, style.axis_width);
        }
        other => panic!("expected hidden swatch rect, got {other:?}"),
    }
    match &elements[3] {
        Element::Text { fill, .. } => assert_eq!(*fill, style.axis_color),
        other => panic!("expected hidden label, got {other:?}"),
    }

    let empty_spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "Jan", "sales": 10}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    let empty = build_scene_with(
        &empty_spec,
        &empty_spec.data,
        &ReaderState::default(),
        &view(),
        &style,
    )
    .unwrap();
    assert!(
        empty
            .legend_elements(&style, (0.0, 0.0), LegendOrientation::Horizontal)
            .is_empty()
    );
}

#[test]
fn to_svg_with_legend_includes_legend_elements() {
    let spec = spec();
    let style = style();
    let scene =
        build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style).unwrap();
    let plain = to_svg(&scene, &style);
    let with_legend =
        to_svg_with_legend(&scene, &style, (20.0, 10.0), LegendOrientation::Horizontal);
    assert!(!plain.contains(">west<"));
    assert!(with_legend.contains(">east<"));
    assert!(with_legend.contains(">west<"));
    let east = ColorScheme::morandi().category_colors(["east", "west"]).unwrap()["east"];
    assert!(
        with_legend.contains(&format!(
            "x=\"20\" y=\"10\" width=\"12\" height=\"12\" fill=\"rgb({},{},{})\"",
            east.r, east.g, east.b
        ))
    );
    assert!(with_legend.len() > plain.len());
}

#[test]
fn to_png_with_legend_paints_swatch_pixels_and_reports_invalid_font() {
    let spec = spec();
    let style = style();
    let scene =
        build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style).unwrap();
    let bytes = to_png_with_legend(
        &scene,
        &style,
        &font_data(),
        (20.0, 10.0),
        LegendOrientation::Horizontal,
    )
    .unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(
        to_png_with_legend(
            &scene,
            &style,
            b"not a font",
            (20.0, 10.0),
            LegendOrientation::Horizontal,
        ),
        Err(PngError::InvalidFont("InvalidFont".to_string()))
    );
    let decoded = tiny_skia::Pixmap::decode_png(&bytes).unwrap();
    let pixel = decoded.pixel(25, 15).unwrap();
    let east = ColorScheme::morandi().category_colors(["east", "west"]).unwrap()["east"];
    assert_eq!(
        (pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()),
        (east.r, east.g, east.b, east.a)
    );
}
