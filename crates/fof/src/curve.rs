//! v2 visual line smoothing: Steffen monotone cubic Hermite (the scheme AntV G2 v5 uses for
//! its `smooth` line shape: d3-shape `curveMonotoneX`) for cartesian paths, and centripetal
//! Catmull-Rom (d3 `curveCatmullRomClosed`) for polar paths. Shape-preserving for monotone
//! cartesian paths, deterministic, no data mutation; the scene uses it for line/area visual
//! style only.

use std::fmt;

/// Sample a cartesian polyline with Steffen monotone cubic Hermite interpolation (the d3
/// `curveMonotoneX` / AntV G2 smooth algorithm).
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
    let tangent = monotone_tangents(&h, &delta);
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

/// Steffen (1990) monotone tangents, matching d3-shape `curveMonotoneX` (the curve AntV G2 v5
/// uses for `shape: 'smooth'`).
fn monotone_tangents(h: &[f64], delta: &[f64]) -> Vec<f64> {
    let n = delta.len() + 1;
    let mut tangent = vec![0.0; n];
    if n == 2 {
        tangent[0] = delta[0];
        tangent[1] = delta[0];
        return tangent;
    }
    let sign = |value: f64| if value < 0.0 { -1.0 } else { 1.0 };
    for index in 1..n - 1 {
        let h0 = h[index - 1];
        let h1 = h[index];
        let s0 = delta[index - 1];
        let s1 = delta[index];
        let p = (s0 * h1 + s1 * h0) / (h0 + h1);
        tangent[index] = (sign(s0) + sign(s1)) * s0.abs().min(s1.abs()).min(0.5 * p.abs());
    }
    // One-sided endpoint slopes (d3 `slope2`): reflect the first interior tangent back across
    // the adjacent secant so the endpoint joins smoothly.
    tangent[0] = (3.0 * delta[0] - tangent[1]) / 2.0;
    let last = n - 1;
    tangent[last] = (3.0 * delta[last - 1] - tangent[last - 1]) / 2.0;
    tangent
}

/// Sample a polyline with centripetal Catmull-Rom interpolation (alpha = 0.5, matching d3-shape
/// `curveCatmullRom` / `curveCatmullRomClosed`, used by AntV G2 v5 for polar smooth lines).
///
/// The curve passes through every input point. `closed` wraps the first/last points; the
/// returned samples then start at the first input point and end there again. Inputs with fewer
/// than three points are returned unchanged (a straight segment has nothing to smooth).
pub fn catmull_rom_smooth(
    points: &[(f64, f64)],
    closed: bool,
    steps: usize,
) -> Result<Vec<(f64, f64)>, CurveError> {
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
    if points.len() < 3 {
        return Ok(points.to_vec());
    }
    let n = points.len();
    let segments = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(segments * steps + 1);
    out.push(points[0]);
    for segment in 0..segments {
        let p1 = points[segment];
        let p2 = if closed {
            points[(segment + 1) % n]
        } else {
            points[segment + 1]
        };
        let p0 = if closed {
            points[(segment + n - 1) % n]
        } else if segment == 0 {
            p1
        } else {
            points[segment - 1]
        };
        let p3 = if closed {
            points[(segment + 2) % n]
        } else if segment + 2 < n {
            points[segment + 2]
        } else {
            p2
        };
        let knot = |a: (f64, f64), b: (f64, f64)| -> f64 {
            let dx = b.0 - a.0;
            let dy = b.1 - a.1;
            (dx * dx + dy * dy).sqrt().sqrt().max(1e-9)
        };
        let t0 = 0.0;
        let t1 = t0 + knot(p0, p1);
        let t2 = t1 + knot(p1, p2);
        let t3 = t2 + knot(p2, p3);
        let span = t2 - t1;
        for sample in 1..=steps {
            let t = t1 + span * (sample as f64 / steps as f64);
            let a1 = lerp_point(p0, p1, (t1 - t) / (t1 - t0), (t - t0) / (t1 - t0));
            let a2 = lerp_point(p1, p2, (t2 - t) / (t2 - t1), (t - t1) / (t2 - t1));
            let a3 = lerp_point(p2, p3, (t3 - t) / (t3 - t2), (t - t2) / (t3 - t2));
            let b1 = lerp_point(a1, a2, (t2 - t) / (t2 - t0), (t - t0) / (t2 - t0));
            let b2 = lerp_point(a2, a3, (t3 - t) / (t3 - t1), (t - t1) / (t3 - t1));
            let c = lerp_point(b1, b2, (t2 - t) / span, (t - t1) / span);
            if !c.0.is_finite() || !c.1.is_finite() {
                return Err(CurveError::NonFiniteValue);
            }
            out.push(c);
        }
    }
    Ok(out)
}

fn lerp_point(a: (f64, f64), b: (f64, f64), wa: f64, wb: f64) -> (f64, f64) {
    (a.0 * wa + b.0 * wb, a.1 * wa + b.1 * wb)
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

    #[test]
    fn steffen_tangents_match_d3_curve_monotone_x() {
        // Three points: the middle slope is zero at the local peak; endpoint slopes reflect the
        // secant back across the middle tangent (d3 slope2): (3 * 1 - 0) / 2 = 1.5.
        let points = [(0.0, 0.0), (1.0, 1.0), (2.0, 0.0)];
        let sampled = monotone_smooth(&points, 2).unwrap();
        assert!((sampled[1].0 - 0.5).abs() < 1e-12);
        assert!(
            (sampled[1].1 - 0.6875).abs() < 1e-12,
            "Steffen midpoint {}",
            sampled[1].1
        );
        assert!(sampled.iter().all(|(_, y)| *y <= 1.0 + 1e-12));
    }

    #[test]
    fn monotone_smoothing_keeps_linear_runs_exact() {
        let points = [(0.0, 0.0), (1.0, 2.0), (2.0, 4.0), (3.0, 6.0)];
        let sampled = monotone_smooth(&points, 4).unwrap();
        for (x, y) in &sampled {
            assert!((y - 2.0 * x).abs() < 1e-12, "linear run bent at {x}: {y}");
        }
    }

    #[test]
    fn catmull_rom_closed_passes_through_knots_and_closes() {
        let points = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let sampled = catmull_rom_smooth(&points, true, 4).unwrap();
        assert_eq!(sampled.len(), points.len() * 4 + 1);
        assert_eq!(sampled[0], points[0]);
        assert_eq!(*sampled.last().unwrap(), points[0]);
        for (index, point) in points.iter().enumerate() {
            let at = sampled[index * 4];
            assert!(
                (at.0 - point.0).abs() < 1e-9 && (at.1 - point.1).abs() < 1e-9,
                "knot {index}: {at:?}"
            );
        }
    }

    #[test]
    fn catmull_rom_short_paths_are_unchanged() {
        let line = [(0.0, 0.0), (1.0, 1.0)];
        assert_eq!(catmull_rom_smooth(&line, true, 4).unwrap(), line.to_vec());
        assert_eq!(catmull_rom_smooth(&line, false, 4).unwrap(), line.to_vec());
    }
}
