//! V2-2 axis primitives and monotone curve tests.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    AxisError, CategoryLayout, CategorySpacing, ContinuousAxis, CurveError, ScaleTransform,
    monotone_smooth,
};

fn approx(left: f64, right: f64) {
    assert!((left - right).abs() < 1e-12, "{left} vs {right}");
}

#[test]
fn continuous_scale_transforms_apply_and_invert() {
    assert_eq!(ScaleTransform::Identity.apply(3.5).unwrap(), 3.5);
    approx(ScaleTransform::Log.apply(1.0).unwrap(), 0.0);
    approx(ScaleTransform::Log.apply(std::f64::consts::E).unwrap(), 1.0);
    approx(ScaleTransform::Sqrt.apply(9.0).unwrap(), 3.0);
    approx(ScaleTransform::Log.invert(2.0).unwrap(), (2.0_f64).exp());
    approx(ScaleTransform::Sqrt.invert(3.0).unwrap(), 9.0);
    assert_eq!(
        ScaleTransform::Log.apply(0.0).unwrap_err(),
        AxisError::LogRequiresPositive
    );
    assert_eq!(
        ScaleTransform::Sqrt.apply(-1.0).unwrap_err(),
        AxisError::SqrtRequiresNonNegative
    );
    assert_eq!(
        ScaleTransform::Identity.apply(f64::NAN).unwrap_err(),
        AxisError::NonFinite("value")
    );
    assert_eq!(
        ScaleTransform::Log.invert(f64::INFINITY).unwrap_err(),
        AxisError::NonFinite("mapped value")
    );
    assert!(ScaleTransform::Identity.is_monotone());
}

#[test]
fn continuous_axis_maps_negative_domain_with_a_zero_ring() {
    let axis = ContinuousAxis::new((-10.0, 30.0), ScaleTransform::Identity, (0.0, 1.0)).unwrap();
    approx(axis.map(-10.0).unwrap(), 0.0);
    approx(axis.map(30.0).unwrap(), 1.0);
    approx(axis.zero_position().unwrap().unwrap(), 0.25);
    approx(axis.map(0.0).unwrap(), 0.25);
    approx(axis.invert(0.25).unwrap(), 0.0);
    approx(axis.invert(0.5).unwrap(), 10.0);

    let positive = ContinuousAxis::new((10.0, 30.0), ScaleTransform::Identity, (0.0, 1.0)).unwrap();
    assert_eq!(positive.zero_position().unwrap(), None);

    let log = ContinuousAxis::new((1.0, 100.0), ScaleTransform::Log, (0.0, 1.0)).unwrap();
    approx(log.map(10.0).unwrap(), 0.5);
    approx(log.invert(0.5).unwrap(), 10.0);

    let sqrt = ContinuousAxis::new((0.0, 16.0), ScaleTransform::Sqrt, (0.0, 1.0)).unwrap();
    approx(sqrt.map(4.0).unwrap(), 0.5);
    approx(sqrt.zero_position().unwrap().unwrap(), 0.0);
    assert_eq!(
        ContinuousAxis::new((1.0, 1.0), ScaleTransform::Identity, (0.0, 1.0)).unwrap_err(),
        AxisError::InvalidDomain
    );
    assert_eq!(
        ContinuousAxis::new((-1.0, 10.0), ScaleTransform::Log, (0.0, 1.0)).unwrap_err(),
        AxisError::LogRequiresPositive
    );
    assert_eq!(
        ContinuousAxis::new((0.0, 10.0), ScaleTransform::Identity, (1.0, 1.0)).unwrap_err(),
        AxisError::ZeroWidthRange
    );
}

#[test]
fn equal_category_intervals_and_subdivision() {
    let layout = CategoryLayout::equal();
    let slots = layout.intervals(3).unwrap();
    assert_eq!(slots.len(), 3);
    approx(slots[0].start, 0.0);
    approx(slots[0].end, 1.0 / 3.0);
    approx(slots[1].center(), 0.5);
    approx(slots[2].end, 1.0);
    assert_eq!(slots[2].slot, 0);
    assert_eq!(slots[2].subdivisions, 1);

    let dodge = layout.subdivide(2).unwrap();
    let slots = dodge.intervals(2).unwrap();
    assert_eq!(slots.len(), 4);
    approx(slots[0].start, 0.0);
    approx(slots[0].end, 0.25);
    approx(slots[1].start, 0.25);
    approx(slots[1].end, 0.5);
    approx(slots[2].start, 0.5);
    approx(slots[2].end, 0.75);
    approx(slots[3].end, 1.0);
    assert_eq!(slots[3].category, 1);
    assert_eq!(slots[3].slot, 1);
    assert_eq!(slots[3].subdivisions, 2);
}

#[test]
fn weighted_and_explicit_category_intervals() {
    let layout = CategoryLayout::weighted(vec![1.0, 2.0, 1.0]);
    let slots = layout.intervals(3).unwrap();
    approx(slots[0].end, 0.25);
    approx(slots[1].start, 0.25);
    approx(slots[1].end, 0.75);
    approx(slots[2].end, 1.0);
    assert_eq!(
        CategoryLayout::weighted(vec![1.0])
            .intervals(2)
            .unwrap_err(),
        AxisError::WeightCountMismatch
    );
    assert_eq!(
        CategoryLayout::weighted(vec![1.0, -1.0])
            .intervals(2)
            .unwrap_err(),
        AxisError::NegativeWeight(1)
    );
    assert_eq!(
        CategoryLayout::weighted(vec![0.0, 0.0])
            .intervals(2)
            .unwrap_err(),
        AxisError::ZeroWeightSum
    );

    let spacing = CategorySpacing::Intervals(vec![(0.0, 0.1), (0.3, 0.6), (0.8, 1.0)]);
    let layout = CategoryLayout {
        spacing,
        subdivisions: 1,
    };
    let slots = layout.intervals(3).unwrap();
    approx(slots[0].width(), 0.1);
    approx(slots[1].start, 0.3);
    approx(slots[2].end, 1.0);
    let overlapping = CategoryLayout {
        spacing: CategorySpacing::Intervals(vec![(0.0, 0.5), (0.4, 0.8)]),
        subdivisions: 1,
    };
    assert_eq!(
        overlapping.intervals(2).unwrap_err(),
        AxisError::IntervalOverlap(1)
    );
    assert_eq!(
        CategoryLayout::equal().subdivide(0).unwrap_err(),
        AxisError::InvalidSubdivision
    );
}

#[test]
fn monotone_smoothing_preserves_shape_and_endpoints() {
    let points = [(0.0, 0.0), (1.0, 1.0), (2.0, 1.5), (3.0, 1.5)];
    let sampled = monotone_smooth(&points, 4).unwrap();
    assert_eq!(sampled.len(), (points.len() - 1) * 4 + 1);
    assert_eq!(sampled[0], points[0]);
    approx(sampled.last().unwrap().0, 3.0);
    approx(sampled.last().unwrap().1, 1.5);
    let mut previous = f64::NEG_INFINITY;
    for (x, y) in &sampled {
        assert!(*x >= previous);
        previous = *x;
        assert!(*y >= -1e-12 && *y <= 1.5 + 1e-12, "overshoot at {y}");
    }
    assert!(
        sampled
            .windows(2)
            .all(|pair| pair[0].1 <= pair[1].1 + 1e-12)
    );

    let linear = [(0.0, 0.0), (1.0, 2.0), (2.0, 4.0)];
    let sampled = monotone_smooth(&linear, 3).unwrap();
    for (x, y) in sampled {
        approx(y, 2.0 * x);
    }

    let local_peak = [(0.0, 0.0), (1.0, 2.0), (2.0, 0.0)];
    let sampled = monotone_smooth(&local_peak, 8).unwrap();
    for (_, y) in sampled {
        assert!((-1e-12..=2.0 + 1e-12).contains(&y));
    }
}

#[test]
fn monotone_smoothing_reports_invalid_input() {
    assert_eq!(
        monotone_smooth(&[(0.0, 0.0)], 0).unwrap_err(),
        CurveError::InvalidSteps
    );
    assert_eq!(
        monotone_smooth(&[(0.0, f64::NAN)], 2).unwrap_err(),
        CurveError::NonFinitePoint(0)
    );
    assert_eq!(
        monotone_smooth(&[(0.0, 0.0), (0.0, 1.0)], 2).unwrap_err(),
        CurveError::NonIncreasingX(1)
    );
    assert_eq!(
        monotone_smooth(&[(0.0, 0.0), (1.0, 1.0), (0.5, 2.0)], 2).unwrap_err(),
        CurveError::NonIncreasingX(2)
    );
    assert!(monotone_smooth(&[], 2).unwrap().is_empty());
}
