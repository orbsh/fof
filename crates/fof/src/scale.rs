//! Position scales and ticks (ADR 0008).
//!
//! Scale domains come from the evaluated rows, never from hidden defaults. The rules that are
//! derived from data are fixed in the contract:
//!
//! - a zero-width linear domain expands by ±0.5 (so one value still maps into the range);
//! - linear ticks are nice 1/2/5 steps inside the domain, five steps target;
//! - a log scale maps positive values by ln; its domain expands by ×/÷10 when zero-width;
//!   log ticks are powers of ten inside the domain (thinned when wider than ten decades);
//! - a band scale divides its range into `n` equal steps; each band occupies 90% of its step,
//!   centred;
//! - a point scale places `n` categories at equal steps, each centred in its step;
//! - discrete domains keep first-appearance order from the evaluated rows.

use crate::data::Datum;

/// Fraction of a band step occupied by the band itself; the remainder is the gap.
pub const BAND_OCCUPANCY: f64 = 0.9;
/// Target number of ticks on a linear scale.
pub const TARGET_TICKS: usize = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct LinearScale {
    pub min: f64,
    pub max: f64,
    pub start: f64,
    pub end: f64,
}

impl LinearScale {
    /// Build a linear scale. A zero-width domain expands by ±0.5.
    pub fn new(mut min: f64, mut max: f64, start: f64, end: f64) -> Self {
        if min > max {
            std::mem::swap(&mut min, &mut max);
        }
        if min == max {
            min -= 0.5;
            max += 0.5;
        }
        Self {
            min,
            max,
            start,
            end,
        }
    }

    /// Map a data value into the range.
    pub fn map(&self, value: f64) -> f64 {
        let t = (value - self.min) / (self.max - self.min);
        self.start + t * (self.end - self.start)
    }

    /// Nice ticks inside the domain (value and formatted label).
    pub fn ticks(&self) -> Vec<(f64, String)> {
        linear_ticks(self.min, self.max, TARGET_TICKS)
    }
}

/// A log10-position axis scale over positive values.
#[derive(Debug, Clone, PartialEq)]
pub struct LogScale {
    pub min: f64,
    pub max: f64,
    pub start: f64,
    pub end: f64,
}

impl LogScale {
    /// Build a log scale over a positive domain. A zero-width domain expands to `[min/10,
    /// max*10]` so one value still maps into the range.
    pub fn new(mut min: f64, mut max: f64, start: f64, end: f64) -> Self {
        if min > max {
            std::mem::swap(&mut min, &mut max);
        }
        if min == max {
            min /= 10.0;
            max *= 10.0;
        }
        Self {
            min,
            max,
            start,
            end,
        }
    }

    /// Map a positive data value into the range; non-positive values clamp to `start`.
    pub fn map(&self, value: f64) -> f64 {
        if value <= 0.0 {
            return self.start;
        }
        let lo = self.min.ln();
        let hi = self.max.ln();
        if hi == lo {
            return self.start;
        }
        let t = (value.ln() - lo) / (hi - lo);
        self.start + t * (self.end - self.start)
    }

    /// Powers of ten inside the domain (thinned to at most about ten ticks).
    pub fn ticks(&self) -> Vec<(f64, String)> {
        let lo = self.min.log10().floor() as i64;
        let hi = self.max.log10().ceil() as i64;
        let span = hi - lo;
        let stride = if span > 10 {
            ((span + 9) / 10).max(1)
        } else {
            1
        };
        let eps = 1e-9;
        let mut ticks = Vec::new();
        let mut exponent = lo;
        while exponent <= hi {
            let value = 10f64.powi(exponent as i32);
            if value >= self.min * (1.0 - eps) && value <= self.max * (1.0 + eps) {
                ticks.push((value, crate::data::format_number(value)));
            }
            exponent += stride;
        }
        if ticks.is_empty() {
            ticks.push((self.min, crate::data::format_number(self.min)));
            if self.max != self.min {
                ticks.push((self.max, crate::data::format_number(self.max)));
            }
        }
        ticks
    }
}

fn nice_step(span: f64, target: usize) -> f64 {
    let raw = span / target as f64;
    if !raw.is_finite() || raw <= 0.0 {
        return 1.0;
    }
    let magnitude = 10f64.powf(raw.log10().floor());
    let normalized = raw / magnitude;
    let factor = if normalized <= 1.0 {
        1.0
    } else if normalized <= 2.0 {
        2.0
    } else if normalized <= 5.0 {
        5.0
    } else {
        10.0
    };
    factor * magnitude
}

fn decimals_for_step(step: f64) -> usize {
    if step >= 1.0 {
        return 0;
    }
    let exponent = step.log10().floor();
    (-exponent).max(0.0) as usize
}

fn format_tick(value: f64, decimals: usize) -> String {
    let mut text = format!("{value:.decimals$}");
    if decimals > 0 && text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text.starts_with("-0") && text.chars().skip(2).all(|c| c == '0' || c == '.') {
        text.remove(0);
    }
    text
}

/// Nice ticks for a linear domain: multiples of a 1/2/5 step strictly inside `[min, max]`.
pub fn linear_ticks(min: f64, max: f64, target: usize) -> Vec<(f64, String)> {
    if !min.is_finite() || !max.is_finite() {
        return Vec::new();
    }
    if min == max {
        return vec![(min, format_number_for_tick(min))];
    }
    let (low, high) = if min < max { (min, max) } else { (max, min) };
    let step = nice_step(high - low, target.max(1));
    let decimals = decimals_for_step(step);
    let eps = step * 1e-9;
    let first = ((low - eps) / step).ceil() as i64;
    let last = ((high + eps) / step).floor() as i64;
    let mut ticks = Vec::new();
    if last >= first {
        let count = (last - first + 1) as usize;
        if count <= 10_000 {
            for i in first..=last {
                let value = i as f64 * step;
                if value >= low - eps && value <= high + eps {
                    let value = if value == 0.0 { 0.0 } else { value };
                    ticks.push((value, format_tick(value, decimals)));
                }
            }
        }
    }
    if ticks.is_empty() {
        ticks.push((low, format_number_for_tick(low)));
        ticks.push((high, format_number_for_tick(high)));
    }
    ticks
}

fn format_number_for_tick(value: f64) -> String {
    crate::data::format_number(value)
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandScale {
    pub domain: Vec<Datum>,
    pub labels: Vec<String>,
    pub start: f64,
    pub end: f64,
}

impl BandScale {
    pub fn new(domain: Vec<Datum>, start: f64, end: f64) -> Self {
        let labels = domain.iter().map(Datum::label).collect();
        Self {
            domain,
            labels,
            start,
            end,
        }
    }

    /// Distance between consecutive category origins.
    pub fn step(&self) -> f64 {
        if self.domain.is_empty() {
            return 0.0;
        }
        (self.end - self.start) / self.domain.len() as f64
    }

    /// Width of one band (90% of its step).
    pub fn bandwidth(&self) -> f64 {
        self.step() * BAND_OCCUPANCY
    }

    fn pad(&self) -> f64 {
        (self.step() - self.bandwidth()) / 2.0
    }

    /// The band's two edges for an index (raw range direction; can be descending on y).
    pub fn band_at(&self, index: usize) -> Option<(f64, f64)> {
        if index >= self.domain.len() {
            return None;
        }
        let start = self.start + index as f64 * self.step() + self.pad();
        Some((start, start + self.bandwidth()))
    }

    /// The band's two edges for a datum.
    pub fn band(&self, datum: &Datum) -> Option<(f64, f64)> {
        let index = self.domain.iter().position(|existing| existing == datum)?;
        self.band_at(index)
    }

    /// Centre of a band by index.
    pub fn center_at(&self, index: usize) -> Option<f64> {
        let (a, b) = self.band_at(index)?;
        Some((a + b) / 2.0)
    }

    /// Centre of a band by datum.
    pub fn center(&self, datum: &Datum) -> Option<f64> {
        let (a, b) = self.band(datum)?;
        Some((a + b) / 2.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PointScale {
    pub domain: Vec<Datum>,
    pub labels: Vec<String>,
    pub start: f64,
    pub end: f64,
}

impl PointScale {
    pub fn new(domain: Vec<Datum>, start: f64, end: f64) -> Self {
        let labels = domain.iter().map(Datum::label).collect();
        Self {
            domain,
            labels,
            start,
            end,
        }
    }

    /// Distance between consecutive point positions.
    pub fn step(&self) -> f64 {
        if self.domain.is_empty() {
            return 0.0;
        }
        (self.end - self.start) / self.domain.len() as f64
    }

    /// Position of a category: the centre of its step (half-step margins at both ends).
    pub fn position_at(&self, index: usize) -> Option<f64> {
        if index >= self.domain.len() {
            return None;
        }
        Some(self.start + (index as f64 + 0.5) * self.step())
    }

    /// Position of a datum.
    pub fn position(&self, datum: &Datum) -> Option<f64> {
        let index = self.domain.iter().position(|existing| existing == datum)?;
        self.position_at(index)
    }
}
