//! v2 visual line smoothing: monotone cubic Hermite interpolation (PCHIP /
//! Fritsch–Carlson). Shape-preserving, deterministic, no data mutation; the scene will use it
//! for line/area visual style only.

use std::fmt;

/// Sample a polyline with monotone cubic Hermite interpolation.
///
/// `points` must have strictly increasing x and finite coordinates. The result includes the
/// first point followed by `steps` samples per segment, ending at the last input point.
/// Monotone interpolation never invents a local extremum between two data points.
///
/// After the shape-preserving PCHIP tangents are chosen, a short curvature-balancing pass scales
/// tangents down (toward zero, never reversing their sign) on segments whose curvature peaks
/// strictly inside the segment rather than at its data endpoints. Straight runs are untouched
/// because their curvature is zero; scaling down stays inside the PCHIP monotonicity region, so
/// the no-invented-extremum guarantee holds.
pub fn monotone_smooth(points: &[(f64, f64)], steps: usize) -> Result<Vec<(f64, f64)>, CurveError> {
    if steps == 0 {
        return Err(CurveError::InvalidSteps);
    }
    if points.is_empty() {
        return Ok(Vec::new());
    }
    for (index, (x, y)) in points.iter().enumerate() {
        if !x.is_finite() || !y.is_finite() {
            return Err(CurveError::NonFinitePoint(index));
        }
    }
    if points.len() == 1 {
        return Ok(points.to_vec());
    }
    let mut h = Vec::with_capacity(points.len() - 1);
    let mut delta = Vec::with_capacity(points.len() - 1);
    for index in 0..points.len() - 1 {
        let dx = points[index + 1].0 - points[index].0;
        if dx <= 0.0 {
            return Err(CurveError::NonIncreasingX(index + 1));
        }
        h.push(dx);
        delta.push((points[index + 1].1 - points[index].1) / dx);
    }

    let n = points.len();
    let mut tangent = monotone_tangents(&h, &delta);
    balance_curvature(&h, points, &mut tangent);
    for value in &tangent {
        if !value.is_finite() {
            return Err(CurveError::NonFiniteValue);
        }
    }

    let mut out = Vec::with_capacity((n - 1) * steps + 1);
    out.push(points[0]);
    for index in 0..n - 1 {
        let (x0, y0) = points[index];
        let (_, y1) = points[index + 1];
        let dx = h[index];
        let m0 = tangent[index];
        let m1 = tangent[index + 1];
        for sample in 1..=steps {
            let t = sample as f64 / steps as f64;
            let t2 = t * t;
            let t3 = t2 * t;
            let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
            let h10 = t3 - 2.0 * t2 + t;
            let h01 = -2.0 * t3 + 3.0 * t2;
            let h11 = t3 - t2;
            let x = x0 + dx * t;
            let y = h00 * y0 + h10 * dx * m0 + h01 * y1 + h11 * dx * m1;
            if !x.is_finite() || !y.is_finite() {
                return Err(CurveError::NonFiniteValue);
            }
            out.push((x, y));
        }
    }
    Ok(out)
}

fn monotone_tangents(h: &[f64], delta: &[f64]) -> Vec<f64> {
    let n = delta.len() + 1;
    let mut tangent = vec![0.0; n];
    if n == 2 {
        tangent[0] = delta[0];
        tangent[1] = delta[0];
        return tangent;
    }
    for index in 1..n - 1 {
        let left = delta[index - 1];
        let right = delta[index];
        if left * right <= 0.0 {
            tangent[index] = 0.0;
        } else {
            let w1 = 2.0 * h[index] + h[index - 1];
            let w2 = h[index] + 2.0 * h[index - 1];
            tangent[index] = (w1 + w2) / (w1 / left + w2 / right);
        }
    }
    tangent[0] = endpoint_tangent(h[0], h[1], delta[0], delta[1]);
    let last = n - 1;
    tangent[last] = endpoint_tangent(h[last - 1], h[last - 2], delta[last - 1], delta[last - 2]);
    tangent
}

const CURVATURE_RELAX_ROUNDS: usize = 16;
const CURVATURE_RELAX_SAMPLES: usize = 12;
const CURVATURE_RELAX_FACTOR: f64 = 0.8;

fn segment_curvature(
    y0: f64,
    y1: f64,
    dx: f64,
    m0: f64,
    m1: f64,
    t: f64,
) -> f64 {
    if dx <= 0.0 {
        return 0.0;
    }
    let t2 = t * t;
    let d1 = ((6.0 * t2 - 6.0 * t) * y0
        + (3.0 * t2 - 4.0 * t + 1.0) * dx * m0
        + (-6.0 * t2 + 6.0 * t) * y1
        + (3.0 * t2 - 2.0 * t) * dx * m1)
        / dx;
    let d2 = ((12.0 * t - 6.0) * y0
        + (6.0 * t - 4.0) * dx * m0
        + (-12.0 * t + 6.0) * y1
        + (6.0 * t - 2.0) * dx * m1)
        / (dx * dx);
    let denom = 1.0 + d1 * d1;
    if !d1.is_finite() || !d2.is_finite() || denom <= 0.0 {
        return 0.0;
    }
    d2.abs() / denom.powf(1.5)
}

fn balance_curvature(h: &[f64], points: &[(f64, f64)], tangent: &mut [f64]) {
    let n = points.len();
    if n < 3 {
        return;
    }
    for _ in 0..CURVATURE_RELAX_ROUNDS {
        let mut scale: Vec<f64> = vec![1.0; n];
        let mut changed = false;
        for index in 0..n - 1 {
            let dx = h[index];
            if dx <= 0.0 {
                continue;
            }
            let y0 = points[index].1;
            let y1 = points[index + 1].1;
            let m0 = tangent[index];
            let m1 = tangent[index + 1];
            let endpoints = segment_curvature(y0, y1, dx, m0, m1, 0.0)
                .max(segment_curvature(y0, y1, dx, m0, m1, 1.0));
            let mut interior: f64 = 0.0;
            for sample in 1..CURVATURE_RELAX_SAMPLES {
                let t = sample as f64 / CURVATURE_RELAX_SAMPLES as f64;
                interior = interior.max(segment_curvature(y0, y1, dx, m0, m1, t));
            }
            if interior > endpoints * (1.0 + 1e-6) + 1e-12 {
                scale[index] = scale[index].min(CURVATURE_RELAX_FACTOR);
                scale[index + 1] = scale[index + 1].min(CURVATURE_RELAX_FACTOR);
                changed = true;
            }
        }
        if !changed {
            break;
        }
        for (value, factor) in tangent.iter_mut().zip(scale) {
            *value *= factor;
        }
    }
}

fn endpoint_tangent(h_near: f64, h_far: f64, d_near: f64, d_far: f64) -> f64 {
    if d_near == 0.0 {
        return 0.0;
    }
    let mut tangent = ((2.0 * h_near + h_far) * d_near - h_near * d_far) / (h_near + h_far);
    if tangent.signum() != d_near.signum() {
        tangent = 0.0;
    } else if d_near.signum() != d_far.signum() && tangent.abs() > 3.0 * d_near.abs() {
        tangent = 3.0 * d_near;
    }
    tangent
}

/// Curve-smoothing error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CurveError {
    InvalidSteps,
    NonFinitePoint(usize),
    NonIncreasingX(usize),
    NonFiniteValue,
}

impl fmt::Display for CurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSteps => write!(f, "steps must be at least 1"),
            Self::NonFinitePoint(index) => write!(f, "point {index} must be finite"),
            Self::NonIncreasingX(index) => {
                write!(f, "x must strictly increase (point {index})")
            }
            Self::NonFiniteValue => write!(f, "interpolated value is not finite"),
        }
    }
}

impl std::error::Error for CurveError {}


#[cfg(test)]
mod tests {
    use super::*;

    fn interior_vs_endpoint(h: f64, y0: f64, y1: f64, m0: f64, m1: f64) -> f64 {
        let ends = segment_curvature(y0, y1, h, m0, m1, 0.0)
            .max(segment_curvature(y0, y1, h, m0, m1, 1.0));
        let interior = (1..32)
            .map(|sample| segment_curvature(y0, y1, h, m0, m1, sample as f64 / 32.0))
            .fold(0.0_f64, f64::max);
        if ends > 0.0 { interior / ends } else { 0.0 }
    }

    #[test]
    fn curvature_relaxation_keeps_peaks_at_data_endpoints() {
        let points = [(0.0, 0.0), (0.5, 1.0), (2.5, 8.0), (3.0, 8.2)];
        let h: Vec<f64> = points.windows(2).map(|pair| pair[1].0 - pair[0].0).collect();
        let delta: Vec<f64> = points
            .windows(2)
            .map(|pair| (pair[1].1 - pair[0].1) / (pair[1].0 - pair[0].0))
            .collect();
        let mut tangent = monotone_tangents(&h, &delta);
        let before = interior_vs_endpoint(h[0], points[0].1, points[1].1, tangent[0], tangent[1]);
        assert!(before > 1.0, "fixture should start with an interior curvature peak");
        balance_curvature(&h, &points, &mut tangent);
        assert!(tangent[0] >= 0.0 && tangent[1] >= 0.0 && tangent[2] >= 0.0 && tangent[3] >= 0.0);
        for index in 0..points.len() - 1 {
            let ratio = interior_vs_endpoint(
                h[index],
                points[index].1,
                points[index + 1].1,
                tangent[index],
                tangent[index + 1],
            );
            assert!(ratio <= 1.02, "segment {index} still bends inside: {ratio}");
        }
    }

    #[test]
    fn curvature_relaxation_keeps_linear_runs_exact() {
        let points = [(0.0, 0.0), (1.0, 2.0), (2.0, 4.0), (3.0, 6.0)];
        let sampled = monotone_smooth(&points, 4).unwrap();
        for (x, y) in &sampled {
            assert!((y - 2.0 * x).abs() < 1e-12, "linear run bent at {x}: {y}");
        }
    }
}
