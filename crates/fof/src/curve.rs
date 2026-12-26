//! v2 visual line smoothing: monotone cubic Hermite interpolation (PCHIP /
//! Fritsch–Carlson). Shape-preserving, deterministic, no data mutation; the scene will use it
//! for line/area visual style only.

use std::fmt;

/// Sample a polyline with monotone cubic Hermite interpolation.
///
/// `points` must have strictly increasing x and finite coordinates. The result includes the
/// first point followed by `steps` samples per segment, ending at the last input point.
/// Monotone interpolation never invents a local extremum between two data points.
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
    let mut tangent = vec![0.0; n];
    if n == 2 {
        tangent[0] = delta[0];
        tangent[1] = delta[0];
    } else {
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
        tangent[last] =
            endpoint_tangent(h[last - 1], h[last - 2], delta[last - 1], delta[last - 2]);
    }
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
