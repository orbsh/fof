//! M33 tests: axis chrome hit testing and legend layout/hit testing.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{AxisPart, Color, LegendOrientation, Margin, Spec, Style, View, build_scene};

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

fn line_scene() -> fof::Scene {
    let spec: Spec =
        serde_json::from_str(include_str!("../../../examples/line-series.json")).unwrap();
    build_scene(&spec, &view(), &style()).unwrap()
}

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "expected {b}, got {a}");
}

#[test]
fn axis_label_tick_and_line_hits_report_channel_and_position() {
    let scene = line_scene();
    let style = style();
    let x_axis = scene.axes.iter().find(|axis| axis.channel == "x").unwrap();
    let tick = &x_axis.ticks[0];

    let label_hit = scene
        .hit_test_axis(tick.label_at.0, tick.label_at.1, &style, 0.5)
        .unwrap();
    assert_eq!(label_hit.channel, "x");
    assert_eq!(label_hit.part, AxisPart::Label);
    assert_eq!(label_hit.label.as_deref(), Some(tick.label.as_str()));
    assert_eq!(label_hit.value, tick.value);
    approx(label_hit.position.unwrap(), tick.tick.0.0);

    let tick_mid = (
        (tick.tick.0.0 + tick.tick.1.0) / 2.0,
        (tick.tick.0.1 + tick.tick.1.1) / 2.0,
    );
    let tick_hit = scene
        .hit_test_axis(tick_mid.0, tick_mid.1, &style, 0.5)
        .unwrap();
    assert_eq!(tick_hit.part, AxisPart::Tick);
    assert_eq!(tick_hit.label.as_deref(), Some(tick.label.as_str()));

    let line_mid = (
        (x_axis.line.0.0 + x_axis.line.1.0) / 2.0,
        (x_axis.line.0.1 + x_axis.line.1.1) / 2.0,
    );
    let line_hits = scene.hit_test_axis_all(line_mid.0, line_mid.1, &style, 1.0);
    assert!(
        line_hits
            .iter()
            .any(|hit| hit.part == AxisPart::Line && hit.channel == "x")
    );
    let y_axis = scene.axes.iter().find(|axis| axis.channel == "y").unwrap();
    let y_tick = &y_axis.ticks[0];
    let y_hit = scene
        .hit_test_axis(y_tick.label_at.0, y_tick.label_at.1, &style, 0.5)
        .unwrap();
    assert_eq!(y_hit.channel, "y");
    assert_eq!(y_hit.part, AxisPart::Label);
    approx(y_hit.position.unwrap(), y_tick.tick.0.1);
    assert!(scene.hit_test_axis(399.0, 1.0, &style, 0.5).is_none());
}

#[test]
fn legend_layout_places_entries_horizontally_and_vertically() {
    let scene = line_scene();
    let style = style();
    let horizontal = scene.legend_layout(&style, (10.0, 20.0), LegendOrientation::Horizontal);
    assert_eq!(horizontal.len(), 2);
    assert_eq!(horizontal[0].series, "east");
    assert_eq!(horizontal[1].series, "west");
    // Entry width: swatch 12 + gap 6 + text estimate for `east` = 42.0.
    approx(horizontal[0].width, 42.0);
    approx(horizontal[0].height, 12.0);
    approx(horizontal[0].x, 10.0);
    approx(horizontal[0].y, 20.0);
    approx(horizontal[0].swatch_x, 10.0);
    approx(horizontal[0].swatch_size, 12.0);
    approx(horizontal[1].x, 10.0 + 42.0 + 12.0);
    approx(horizontal[1].y, 20.0);
    assert!(!horizontal[0].hidden);
    assert!(horizontal[0].color.is_some());
    let vertical = scene.legend_layout(&style, (5.0, 6.0), LegendOrientation::Vertical);
    approx(vertical[0].x, 5.0);
    approx(vertical[1].x, 5.0);
    approx(vertical[1].y, 6.0 + 12.0 + 12.0);
}

#[test]
fn legend_width_reserves_room_for_wide_glyphs_like_ampersand() {
    let mut scene = line_scene();
    scene.controls.legend[0].series = "R&D".to_string();
    let style = style();
    let item = &scene.legend_layout(&style, (0.0, 0.0), LegendOrientation::Horizontal)[0];
    // R&D is wider than three lowercase letters; the old 0.6-average estimate gave 21.6 px
    // for the text and truncated it with ellipsis in the DOM legend.
    assert!(item.width >= 12.0 + 6.0 + 25.34, "width {}", item.width);
}

#[test]
fn legend_hit_testing_respects_boxes_gaps_and_tolerance() {
    let mut scene = line_scene();
    let style = style();
    let origin = (10.0, 20.0);
    let hit = scene
        .hit_test_legend(
            12.0,
            24.0,
            &style,
            origin,
            LegendOrientation::Horizontal,
            0.0,
        )
        .unwrap();
    assert_eq!(hit.index, 0);
    assert_eq!(hit.series, "east");
    assert!(!hit.hidden);
    let second = scene
        .hit_test_legend(
            80.0,
            30.0,
            &style,
            origin,
            LegendOrientation::Horizontal,
            0.0,
        )
        .unwrap();
    assert_eq!(second.index, 1);
    assert_eq!(second.series, "west");
    // Mid-gap between entries: outside with zero tolerance, inside with tolerance 7.
    let gap_x = 10.0 + 42.0 + 6.0;
    assert!(
        scene
            .hit_test_legend(
                gap_x,
                24.0,
                &style,
                origin,
                LegendOrientation::Horizontal,
                0.0
            )
            .is_none()
    );
    let tolerant = scene
        .hit_test_legend(
            gap_x,
            24.0,
            &style,
            origin,
            LegendOrientation::Horizontal,
            7.0,
        )
        .unwrap();
    assert_eq!(tolerant.index, 0);
    assert!(
        scene
            .hit_test_legend(
                300.0,
                200.0,
                &style,
                origin,
                LegendOrientation::Horizontal,
                0.0
            )
            .is_none()
    );

    scene.controls.legend[1].hidden = true;
    let hidden = scene
        .hit_test_legend(
            80.0,
            30.0,
            &style,
            origin,
            LegendOrientation::Horizontal,
            0.0,
        )
        .unwrap();
    assert!(hidden.hidden);
}

#[test]
fn legend_layout_and_hit_work_vertically_and_empty_legend() {
    let scene = line_scene();
    let style = style();
    let origin = (5.0, 6.0);
    let hit = scene
        .hit_test_legend(6.0, 7.0, &style, origin, LegendOrientation::Vertical, 0.0)
        .unwrap();
    assert_eq!(hit.series, "east");
    let hit2 = scene
        .hit_test_legend(6.0, 31.0, &style, origin, LegendOrientation::Vertical, 0.0)
        .unwrap();
    assert_eq!(hit2.series, "west");

    let empty_spec: Spec =
        serde_json::from_str(include_str!("../../../examples/bar.json")).unwrap();
    let empty_scene = build_scene(&empty_spec, &view(), &style).unwrap();
    assert!(empty_scene.controls.legend.is_empty());
    assert!(
        empty_scene
            .legend_layout(&style, origin, LegendOrientation::Vertical)
            .is_empty()
    );
    assert!(
        empty_scene
            .hit_test_legend(6.0, 7.0, &style, origin, LegendOrientation::Vertical, 0.0)
            .is_none()
    );
}
