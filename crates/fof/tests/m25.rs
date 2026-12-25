//! M25 tests: geometry path morphing across mark structures.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::Geometry;

fn points(geometry: &Geometry) -> &[(f64, f64)] {
    match geometry {
        Geometry::Polyline { points } | Geometry::Polygon { points } => points,
        other => panic!("expected path geometry, got {other:?}"),
    }
}

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "expected {b}, got {a}");
}

#[test]
fn same_variant_geometries_interpolate_parameters() {
    let rect_from = Geometry::Rect {
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 20.0,
    };
    let rect_to = Geometry::Rect {
        x: 10.0,
        y: 20.0,
        width: 30.0,
        height: 40.0,
    };
    assert_eq!(
        rect_from.morph(&rect_to, 0.5),
        Geometry::Rect {
            x: 5.0,
            y: 10.0,
            width: 20.0,
            height: 30.0
        }
    );
    let circle_from = Geometry::Circle {
        cx: 0.0,
        cy: 0.0,
        r: 2.0,
    };
    let circle_to = Geometry::Circle {
        cx: 10.0,
        cy: 20.0,
        r: 6.0,
    };
    assert_eq!(
        circle_from.morph(&circle_to, 0.25),
        Geometry::Circle {
            cx: 2.5,
            cy: 5.0,
            r: 3.0
        }
    );
    assert_eq!(
        Geometry::Text { x: 0.0, y: 0.0 }.morph(&Geometry::Text { x: 10.0, y: 4.0 }, 0.5),
        Geometry::Text { x: 5.0, y: 2.0 }
    );
    assert_eq!(rect_from.morph(&rect_to, 0.0), rect_from);
    assert_eq!(rect_from.morph(&rect_to, 1.0), rect_to);
}

#[test]
fn polylines_with_different_point_counts_resample_by_length() {
    let from = Geometry::Polyline {
        points: vec![(0.0, 0.0), (10.0, 0.0)],
    };
    let to = Geometry::Polyline {
        points: vec![(0.0, 0.0), (5.0, 10.0), (10.0, 0.0)],
    };
    let halfway = from.morph(&to, 0.5);
    let pts = points(&halfway);
    assert_eq!(pts.len(), 3);
    approx(pts[0].0, 0.0);
    approx(pts[0].1, 0.0);
    approx(pts[1].0, 5.0);
    approx(pts[1].1, 5.0);
    approx(pts[2].0, 10.0);
    approx(pts[2].1, 0.0);
    assert_eq!(points(&from.morph(&to, 1.0)), points(&to));
}

#[test]
fn polygons_with_different_vertex_counts_morph_as_closed_loops() {
    let from = Geometry::Polygon {
        points: vec![(0.0, 0.0), (10.0, 0.0), (5.0, 10.0)],
    };
    let to = Geometry::Polygon {
        points: vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)],
    };
    let halfway = from.morph(&to, 0.5);
    let pts = points(&halfway);
    assert_eq!(pts.len(), 4);
    for (x, y) in pts {
        assert!(*x >= -1e-6 && *x <= 10.0 + 1e-6, "x out of range: {x}");
        assert!(*y >= -1e-6 && *y <= 10.0 + 1e-6, "y out of range: {y}");
    }
    // A duplicated closing vertex is dropped before cyclic resampling.
    let closed_from = Geometry::Polygon {
        points: vec![(0.0, 0.0), (10.0, 0.0), (5.0, 10.0), (0.0, 0.0)],
    };
    assert_eq!(points(&closed_from.morph(&from, 0.5)).len(), 3);
}

#[test]
fn cross_variant_rect_to_circle_becomes_a_morphed_polygon() {
    let from = Geometry::Rect {
        x: 0.0,
        y: 0.0,
        width: 20.0,
        height: 10.0,
    };
    let to = Geometry::Circle {
        cx: 10.0,
        cy: 5.0,
        r: 5.0,
    };
    let start = from.morph(&to, 0.0);
    let middle = from.morph(&to, 0.5);
    let end = from.morph(&to, 1.0);
    assert!(matches!(start, Geometry::Polygon { .. }));
    assert_eq!(points(&start).len(), 32);
    assert_eq!(points(&middle).len(), 32);
    assert_eq!(points(&end).len(), 32);
    for (x, y) in points(&start) {
        assert!(*x >= -1e-6 && *x <= 20.0 + 1e-6);
        assert!(*y >= -1e-6 && *y <= 10.0 + 1e-6);
    }
    for (x, y) in points(&end) {
        approx((*x - 10.0).powi(2) + (*y - 5.0).powi(2), 25.0);
    }
    for ((sx, sy), (ex, ey)) in points(&start).iter().zip(points(&end)) {
        let expected = ((sx + ex) / 2.0, (sy + ey) / 2.0);
        assert!(
            points(&middle)
                .iter()
                .any(|(mx, my)| (*mx - expected.0).abs() < 1e-6 && (*my - expected.1).abs() < 1e-6)
        );
    }
}

#[test]
fn wedge_and_text_participate_in_cross_variant_morphs() {
    let wedge = Geometry::Wedge {
        cx: 0.0,
        cy: 0.0,
        r_inner: 0.0,
        r_outer: 10.0,
        angle_start: 0.0,
        angle_end: std::f64::consts::FRAC_PI_2,
    };
    let rect = Geometry::Rect {
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
    };
    let morphed = wedge.morph(&rect, 0.5);
    assert_eq!(points(&morphed).len(), 26);
    let text = Geometry::Text { x: 3.0, y: 4.0 };
    let circle = Geometry::Circle {
        cx: 3.0,
        cy: 4.0,
        r: 1.0,
    };
    let morphed_text = text.morph(&circle, 0.5);
    assert_eq!(points(&morphed_text).len(), 32);
    for (x, y) in points(&morphed_text) {
        approx((*x - 3.0).powi(2) + (*y - 4.0).powi(2), 0.25);
    }
}
