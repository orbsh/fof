//! M2 scene tests: scales/ticks, axes, mark geometry, readouts and SVG output.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{ColorScheme, 
    BAND_OCCUPANCY, Color, Domain, Element, Geometry, Margin, Mark, ScaleType, SceneError, Spec,
    Style, TextAnchor, View, build_scene, linear_ticks, to_svg,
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

fn parse(text: &str) -> Spec {
    serde_json::from_str(text).unwrap()
}

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

fn rect_of(geometry: &Geometry) -> (f64, f64, f64, f64) {
    match geometry {
        Geometry::Rect {
            x,
            y,
            width,
            height,
        } => (*x, *y, *width, *height),
        other => panic!("not a rect: {other:?}"),
    }
}

#[test]
fn linear_scale_maps_and_expands_a_zero_width_domain() {
    let scale = fof::LinearScale::new(0.0, 18.0, 260.0, 20.0);
    approx(scale.map(0.0), 260.0);
    approx(scale.map(18.0), 20.0);
    approx(scale.map(9.0), 140.0);

    let degenerate = fof::LinearScale::new(10.0, 10.0, 0.0, 100.0);
    approx(degenerate.min, 9.5);
    approx(degenerate.max, 10.5);
    approx(degenerate.map(10.0), 50.0);
}

#[test]
fn linear_ticks_use_nice_steps_inside_the_domain() {
    let ticks = linear_ticks(0.0, 18.0, 5);
    let labels: Vec<&str> = ticks.iter().map(|(_, label)| label.as_str()).collect();
    assert_eq!(labels, ["0", "5", "10", "15"]);

    let ticks = linear_ticks(0.0, 1.0, 5);
    let labels: Vec<&str> = ticks.iter().map(|(_, label)| label.as_str()).collect();
    assert_eq!(labels, ["0", "0.2", "0.4", "0.6", "0.8", "1"]);

    let ticks = linear_ticks(-3.0, 7.0, 5);
    assert!(ticks.iter().any(|(value, _)| *value == 0.0));
    assert!(
        ticks
            .iter()
            .all(|(value, _)| *value >= -3.0 && *value <= 7.0)
    );
}

#[test]
fn band_and_point_scales_follow_the_fixed_rules() {
    use fof::Datum;
    let jan = Datum::Str("Jan".to_string());
    let feb = Datum::Str("Feb".to_string());
    let band = fof::BandScale::new(vec![jan.clone(), feb.clone()], 50.0, 380.0);
    approx(band.step(), 165.0);
    approx(band.bandwidth(), 165.0 * BAND_OCCUPANCY);
    let (a, b) = band.band(&jan).unwrap();
    approx(a, 50.0 + 165.0 * 0.05);
    approx(b, 50.0 + 165.0 * 0.95);
    approx(band.center(&jan).unwrap(), 132.5);

    let point = fof::PointScale::new(vec![jan.clone(), feb.clone()], 50.0, 380.0);
    approx(point.position(&jan).unwrap(), 132.5);
    approx(point.position(&feb).unwrap(), 297.5);
}

#[test]
fn bar_example_computes_geometry_axes_and_readouts() {
    let spec = parse(include_str!("../../../examples/bar.json"));
    let scene = build_scene(&spec, &view(), &style()).unwrap();

    // Plot rect: left 50, right 380, top 20, bottom 260.
    // x band: step 165, bandwidth 148.5, pad 8.25 -> Jan band 58.25..206.75.
    // y linear includes zero: domain 0..18 maps 260..20.
    assert_eq!(scene.marks.len(), 2);
    assert_eq!(scene.marks[0].rows, ["r1"]);
    assert_eq!(scene.marks[0].series, None);
    let (x, y, w, h) = rect_of(&scene.marks[0].geometry);
    approx(x, 58.25);
    approx(y, 100.0);
    approx(w, 148.5);
    approx(h, 160.0);

    let (x, y, w, h) = rect_of(&scene.marks[1].geometry);
    approx(x, 223.25);
    approx(y, 20.0);
    approx(w, 148.5);
    approx(h, 240.0);

    // Scales readout.
    let x_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "x")
        .unwrap();
    assert_eq!(x_scale.scale, ScaleType::Band);
    assert_eq!(
        x_scale.domain,
        Domain::Discrete(vec!["Jan".to_string(), "Feb".to_string()])
    );
    assert_eq!(x_scale.range, Some((50.0, 380.0)));
    assert_eq!(x_scale.ticks.len(), 2);
    assert_eq!(x_scale.ticks[0].label, "Jan");
    approx(x_scale.ticks[0].position, 132.5);
    approx(x_scale.ticks[1].position, 297.5);

    let y_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(y_scale.scale, ScaleType::Linear);
    assert_eq!(
        y_scale.domain,
        Domain::Continuous {
            min: 0.0,
            max: 18.0
        }
    );
    let labels: Vec<&str> = y_scale
        .ticks
        .iter()
        .map(|tick| tick.label.as_str())
        .collect();
    assert_eq!(labels, ["0", "5", "10", "15"]);
    approx(y_scale.ticks[0].position, 260.0);
    approx(y_scale.ticks[3].position, 60.0);

    // Axes.
    let x_axis = scene.axes.iter().find(|axis| axis.channel == "x").unwrap();
    assert_eq!(x_axis.line, ((50.0, 260.0), (380.0, 260.0)));
    assert_eq!(x_axis.ticks.len(), 2);
    assert_eq!(x_axis.ticks[0].label, "Jan");
    assert_eq!(x_axis.ticks[0].anchor, TextAnchor::Middle);
    approx(x_axis.ticks[0].label_at.0, 132.5);
    approx(x_axis.ticks[0].label_at.1, 260.0 + 4.0 + 5.0 + 6.0);

    let y_axis = scene.axes.iter().find(|axis| axis.channel == "y").unwrap();
    assert_eq!(y_axis.ticks[0].anchor, TextAnchor::End);
    approx(y_axis.ticks[0].label_at.0, 50.0 - 4.0 - 5.0);

    assert_eq!(scene.readout.rows_in, 2);
    assert_eq!(scene.readout.rows_out, 2);
    assert_eq!(scene.readout.marks, 2);
    assert_eq!(scene.readout.empty_reason, None);

    // Paint list: background, 2 axis lines, 6 tick lines, 6 labels, 2 bars.
    assert!(matches!(scene.elements[0], Element::Rect { .. }));
    assert_eq!(scene.elements.len(), 1 + 2 + 6 + 6 + 2);
}

#[test]
fn line_series_groups_rows_explicitly_and_uses_the_palette() {
    let mut spec = parse(include_str!("../../../examples/line-series.json"));
    spec.line.smooth = false;
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.marks.len(), 2);
    assert_eq!(scene.marks[0].mark, Mark::Line);
    assert_eq!(scene.marks[0].series.as_deref(), Some("east"));
    assert_eq!(scene.marks[0].rows, ["a1", "a3"]);
    assert_eq!(scene.marks[1].series.as_deref(), Some("west"));
    assert_eq!(scene.marks[1].rows, ["a2", "a4"]);

    let Geometry::Polyline { points } = &scene.marks[0].geometry else {
        panic!("expected polyline");
    };
    approx(points[0].0, 132.5);
    approx(points[1].0, 297.5);
    approx(points[0].1, 260.0);
    approx(points[1].1, 260.0 + (12.0 - 10.0) / 6.0 * (20.0 - 260.0));

    let colors: Vec<Color> = scene
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Polyline { stroke, .. } => Some(*stroke),
            _ => None,
        })
        .collect();
    let scheme = style().color_scheme;
    let expected = scheme.category_colors(["east", "west"]).unwrap();
    assert_eq!(colors, vec![expected["east"], expected["west"]]);

    let y_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(
        y_scale.domain,
        Domain::Continuous {
            min: 10.0,
            max: 16.0
        }
    );
    let color_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "color")
        .unwrap();
    assert_eq!(
        color_scale.domain,
        Domain::Discrete(vec!["east".to_string(), "west".to_string()])
    );
}

#[test]
fn area_closes_to_the_zero_baseline() {
    let spec = parse(
        &json!({
            "coordinate": "cartesian",
            "data": {"rows": [
                {"id": "r1", "fields": {"month": "Jan", "sales": 1}},
                {"id": "r2", "fields": {"month": "Feb", "sales": 3}}
            ]},
            "mark": "line",
            "line": {"fill": true, "smooth": false},
            "encoding": {
                "x": {"field": "month", "scale": "band"},
                "y": {"field": "sales", "scale": "linear"}
            }
        })
        .to_string(),
    );
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.marks.len(), 1);
    let Geometry::Polygon { points } = &scene.marks[0].geometry else {
        panic!("expected polygon");
    };
    assert_eq!(points.len(), 4);
    // Baseline: y(0) = 260; the polygon returns along it from last x to first x.
    approx(points[2].1, 260.0);
    approx(points[3].1, 260.0);
    approx(points[2].0, points[1].0);
    approx(points[3].0, points[0].0);
    let y_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(y_scale.domain, Domain::Continuous { min: 0.0, max: 3.0 });
}

#[test]
fn point_size_channel_maps_the_domain_to_the_radius_range() {
    let spec = parse(
        &json!({
            "coordinate": "cartesian",
            "data": {"rows": [
                {"id": "r1", "fields": {"x": 1, "y": 10, "w": 1}},
                {"id": "r2", "fields": {"x": 2, "y": 20, "w": 2}}
            ]},
            "mark": "point",
            "encoding": {
                "x": {"field": "x", "scale": "linear"},
                "y": {"field": "y", "scale": "linear"},
                "size": {"field": "w", "scale": "linear"}
            }
        })
        .to_string(),
    );
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.marks.len(), 2);
    let radii: Vec<f64> = scene
        .marks
        .iter()
        .map(|mark| match mark.geometry {
            Geometry::Circle { r, .. } => r,
            ref other => panic!("expected circle: {other:?}"),
        })
        .collect();
    approx(radii[0], 3.0);
    approx(radii[1], 9.0);
    let size_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "size")
        .unwrap();
    assert_eq!(size_scale.range, Some((3.0, 9.0)));
}

#[test]
fn horizontal_bars_use_the_band_y_axis_and_zero_baseline_on_x() {
    let spec = parse(
        &json!({
            "coordinate": "cartesian",
            "data": {"rows": [
                {"id": "r1", "fields": {"cat": "A", "value": 5}}
            ]},
            "mark": "bar",
            "encoding": {
                "x": {"field": "value", "scale": "linear"},
                "y": {"field": "cat", "scale": "band"}
            }
        })
        .to_string(),
    );
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let (x, y, w, h) = rect_of(&scene.marks[0].geometry);
    approx(x, 50.0);
    approx(w, 330.0);
    // y band range is (260, 20): one band spans 248..32 (90% of 240, centred).
    approx(y, 32.0);
    approx(h, 216.0);
    let x_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "x")
        .unwrap();
    assert_eq!(x_scale.domain, Domain::Continuous { min: 0.0, max: 5.0 });
}

#[test]
fn aggregate_example_feeds_the_scene_from_its_output_columns() {
    let spec = parse(include_str!("../../../examples/aggregate.json"));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.readout.rows_in, 3);
    assert_eq!(scene.readout.rows_out, 2);
    assert_eq!(scene.marks.len(), 2);
    // Sorted desc by total: Jan 20, Feb 18.
    assert_eq!(scene.marks[0].rows, ["Jan"]);
    assert_eq!(scene.marks[1].rows, ["Feb"]);
    let x_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "x")
        .unwrap();
    assert_eq!(
        x_scale.domain,
        Domain::Discrete(vec!["Jan".to_string(), "Feb".to_string()])
    );
    let y_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(
        y_scale.domain,
        Domain::Continuous {
            min: 0.0,
            max: 20.0
        }
    );
}

#[test]
fn render_refusals_carry_paths() {
    let mut spec = parse(include_str!("../../../examples/bar.json"));
    spec.mark = Mark::Point;
    spec.transforms = vec![fof::Transform::Stack {
        axis: fof::LayoutAxis::Y,
    }];
    let error = build_scene(&spec, &view(), &style()).unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. } if path.to_string() == "transforms[0]"
    ));

    let mut spec = parse(include_str!("../../../examples/bar.json"));
    spec.encoding.shape = Some(fof::Channel {
        field: "month".to_string(),
        scale: ScaleType::Band,
    });
    let error = build_scene(&spec, &view(), &style()).unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. } if path.to_string() == "encoding.shape"
    ));

    let mut spec = parse(include_str!("../../../examples/bar.json"));
    spec.encoding.size = Some(fof::Channel {
        field: "sales".to_string(),
        scale: ScaleType::Linear,
    });
    let error = build_scene(&spec, &view(), &style()).unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. } if path.to_string() == "encoding.size"
    ));

    let mut spec = parse(include_str!("../../../examples/line-series.json"));
    spec.encoding.color = Some(fof::Channel {
        field: "month".to_string(),
        scale: ScaleType::Band,
    });
    let error = build_scene(&spec, &view(), &style()).unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. } if path.to_string() == "encoding.color.field"
    ));

    let invalid: Spec = parse(
        &json!({
            "coordinate": "cartesian",
            "data": {"rows": []},
            "mark": "bar",
            "encoding": {
                "x": {"field": "month", "scale": "band"},
                "y": {"field": "sales", "scale": "linear"}
            }
        })
        .to_string(),
    );
    assert!(matches!(
        build_scene(&invalid, &view(), &style()).unwrap_err(),
        SceneError::Invalid(_)
    ));
}

#[test]
fn svg_output_contains_the_paint_list_and_escapes_text() {
    let spec = parse(
        &json!({
            "coordinate": "cartesian",
            "data": {"rows": [
                {"id": "r1", "fields": {"month": "A<&>", "sales": 12}}
            ]},
            "mark": "bar",
            "encoding": {
                "x": {"field": "month", "scale": "band"},
                "y": {"field": "sales", "scale": "linear"}
            }
        })
        .to_string(),
    );
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let svg = to_svg(&scene, &style());
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"300\" viewBox=\"0 0 400 300\" font-family=\"Test Sans\">\n"), "{svg}");
    assert!(
        svg.contains(
            "<rect x=\"0\" y=\"0\" width=\"400\" height=\"300\" fill=\"rgb(255,255,255)\"/>"
        ),
        "{svg}"
    );
    let series = ColorScheme::morandi().category_colors(["series"]).unwrap()["series"];
    assert!(
        svg.contains(&format!(
            "fill=\"rgba({},{},{},0.3)\" stroke=\"rgb({},{},{})\" stroke-width=\"1\"",
            series.r, series.g, series.b, series.r, series.g, series.b
        )),
        "{svg}"
    );
    assert!(svg.contains("stroke=\"rgb(100,100,100)\""), "{svg}");
    assert!(svg.contains("A&lt;&amp;&gt;"), "{svg}");
    assert!(svg.contains("text-anchor=\"middle\""), "{svg}");
    assert!(svg.contains("dominant-baseline=\"central\""), "{svg}");
    assert!(svg.ends_with("</svg>\n"));
}

#[test]
fn svg_for_the_bar_example_is_stable() {
    let spec = parse(include_str!("../../../examples/bar.json"));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let svg = to_svg(&scene, &style());
    let series = ColorScheme::morandi().category_colors(["series"]).unwrap()["series"];
    assert!(
        svg.contains(&format!(
            "<rect x=\"58.25\" y=\"100\" width=\"148.5\" height=\"160\" fill=\"rgba({},{},{},0.3)\" stroke=\"rgb({},{},{})\" stroke-width=\"1\"/>",
            series.r, series.g, series.b, series.r, series.g, series.b
        )),
        "{svg}"
    );
    assert!(
        svg.contains(&format!(
            "<rect x=\"223.25\" y=\"20\" width=\"148.5\" height=\"240\" fill=\"rgba({},{},{},0.3)\" stroke=\"rgb({},{},{})\" stroke-width=\"1\"/>",
            series.r, series.g, series.b, series.r, series.g, series.b
        )),
        "{svg}"
    );
    assert!(svg.contains(">Jan</text>"), "{svg}");
    assert!(svg.contains(">Feb</text>"), "{svg}");
    assert!(svg.contains(">15</text>"), "{svg}");
}
