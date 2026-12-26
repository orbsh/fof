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

/// A square-root positional scale over non-negative values (area-proportional radius encoding).
#[derive(Debug, Clone, PartialEq)]
pub struct SqrtScale {
    pub min: f64,
    pub max: f64,
    pub start: f64,
    pub end: f64,
}

impl SqrtScale {
    /// Build a sqrt scale over a non-negative domain. A zero-width domain expands by half a
    /// square-root unit on each side so one value still maps into the range.
    pub fn new(mut min: f64, mut max: f64, start: f64, end: f64) -> Self {
        min = min.max(0.0);
        max = max.max(0.0);
        if min > max {
            std::mem::swap(&mut min, &mut max);
        }
        if min == max {
            let root = min.sqrt();
            let low = (root - 0.5).max(0.0);
            let high = root + 0.5;
            min = low * low;
            max = high * high;
        }
        Self {
            min,
            max,
            start,
            end,
        }
    }

    /// Map a non-negative data value into the range; negative values clamp to `start`.
    pub fn map(&self, value: f64) -> f64 {
        if value <= 0.0 {
            return self.start;
        }
        let lo = self.min.sqrt();
        let hi = self.max.sqrt();
        if hi == lo {
            return self.start;
        }
        let t = (value.sqrt() - lo) / (hi - lo);
        self.start + t * (self.end - self.start)
    }

    /// Linear ticks in square-root space, labelled and returned in raw data units.
    pub fn ticks(&self) -> Vec<(f64, String)> {
        let lo = self.min.sqrt();
        let hi = self.max.sqrt();
        let mut ticks: Vec<(f64, String)> = linear_ticks(lo, hi, TARGET_TICKS)
            .into_iter()
            .map(|(value, _)| {
                let raw = value * value;
                let raw = raw.max(self.min).min(self.max);
                (raw, crate::data::format_number(raw))
            })
            .collect();
        if ticks.is_empty() {
            ticks.push((self.min, crate::data::format_number(self.min)));
            if self.max != self.min {
                ticks.push((self.max, crate::data::format_number(self.max)));
            }
        }
        ticks
    }
}

/// A time axis scale over UTC milliseconds. Values may be given as ISO-8601 strings or as
/// numeric Unix epoch milliseconds; labels are UTC.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeScale {
    pub min: f64,
    pub max: f64,
    pub start: f64,
    pub end: f64,
}

const DAY_MS: f64 = 86_400_000.0;
const HOUR_MS: f64 = 3_600_000.0;
const MINUTE_MS: f64 = 60_000.0;

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { y + 1 } else { y }, month, day)
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Parse an ISO-8601 date (`YYYY-MM-DD`) or datetime (`YYYY-MM-DD[T ]HH:MM[:SS[.fff]][Z|±HH:MM]`)
/// into UTC milliseconds since the Unix epoch. Missing timezone means UTC.
pub fn parse_time_str(text: &str) -> Option<f64> {
    if !text.is_ascii() {
        return None;
    }
    let (date_part, rest) = match text.find(['T', ' ']) {
        Some(index) => (&text[..index], Some(&text[index + 1..])),
        None => (text, None),
    };
    if date_part.len() != 10 {
        return None;
    }
    let bytes = date_part.as_bytes();
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: i64 = date_part[0..4].parse().ok()?;
    let month: u32 = date_part[5..7].parse().ok()?;
    let day: u32 = date_part[8..10].parse().ok()?;
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    let mut hour: u32 = 0;
    let mut minute: u32 = 0;
    let mut second: u32 = 0;
    let mut millis: u32 = 0;
    let mut offset_minutes: i64 = 0;
    if let Some(time_part) = rest {
        let (clock, zone) = split_zone(time_part)?;
        let clock_bytes = clock.as_bytes();
        if clock_bytes.len() < 5 || clock_bytes[2] != b':' {
            return None;
        }
        hour = clock[0..2].parse().ok()?;
        minute = clock[3..5].parse().ok()?;
        let mut rest_clock = &clock[5..];
        if let Some(after_colon) = rest_clock.strip_prefix(':') {
            if after_colon.len() < 2 {
                return None;
            }
            second = after_colon[0..2].parse().ok()?;
            rest_clock = &after_colon[2..];
        } else if rest_clock.is_empty() {
            rest_clock = "";
        } else {
            return None;
        }
        if let Some(fraction) = rest_clock.strip_prefix('.') {
            if fraction.is_empty() || !fraction.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let mut padded = fraction.to_string();
            if padded.len() > 3 {
                padded.truncate(3);
            }
            while padded.len() < 3 {
                padded.push('0');
            }
            millis = padded.parse().ok()?;
        } else if !rest_clock.is_empty() {
            return None;
        }
        if hour > 23 || minute > 59 || second > 59 {
            return None;
        }
        offset_minutes = parse_zone(zone)?;
    }
    let days = days_from_civil(year, month, day);
    let ms = days as f64 * DAY_MS
        + hour as f64 * HOUR_MS
        + minute as f64 * MINUTE_MS
        + second as f64 * 1000.0
        + millis as f64
        - offset_minutes as f64 * MINUTE_MS;
    Some(ms)
}

fn split_zone(time: &str) -> Option<(&str, &str)> {
    if let Some(clock) = time.strip_suffix('Z') {
        return Some((clock, "Z"));
    }
    if let Some(index) = time.rfind(['+', '-']) {
        return Some((&time[..index], &time[index..]));
    }
    Some((time, ""))
}

fn parse_zone(zone: &str) -> Option<i64> {
    if zone.is_empty() || zone == "Z" || zone == "z" {
        return Some(0);
    }
    let sign = match zone.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let rest = &zone[1..];
    let (hours, minutes) = match rest.find(':') {
        Some(index) => (&rest[..index], &rest[index + 1..]),
        None if rest.len() == 4 => (&rest[..2], &rest[2..]),
        None => return None,
    };
    if hours.len() != 2 || minutes.len() != 2 {
        return None;
    }
    let h: i64 = hours.parse().ok()?;
    let m: i64 = minutes.parse().ok()?;
    if h > 23 || m > 59 {
        return None;
    }
    Some(sign * (h * 60 + m))
}

/// Interpret a datum as UTC milliseconds for a time scale.
pub fn time_ms(datum: &Datum) -> Option<f64> {
    match datum {
        Datum::Number(n) if n.is_finite() => Some(*n),
        Datum::Str(s) => parse_time_str(s),
        _ => None,
    }
}

/// Format epoch milliseconds as a UTC ISO-8601 timestamp with milliseconds. Returns `None` for
/// non-finite values or years outside the four-digit calendar range accepted by
/// [`parse_time_str`].
pub(crate) fn format_time_ms(ms: f64) -> Option<String> {
    if !ms.is_finite() {
        return None;
    }
    let total = ms.floor() as i64;
    let days = total.div_euclid(86_400_000);
    let rem = total.rem_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    if !(0..=9999).contains(&year) {
        return None;
    }
    let hour = rem / 3_600_000;
    let minute = (rem % 3_600_000) / 60_000;
    let second = (rem % 60_000) / 1_000;
    let millis = rem % 1_000;
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z"
    ))
}

fn time_parts(ms: f64) -> (i64, u32, u32, u32, u32) {
    let total = ms.floor() as i64;
    let days = total.div_euclid(86_400_000);
    let rem = total.rem_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    let hour = (rem / 3_600_000) as u32;
    let minute = (rem % 3_600_000 / 60_000) as u32;
    (year, month, day, hour, minute)
}

fn time_label(ms: f64, granularity: TimeGranularity) -> String {
    let (year, month, day, hour, minute) = time_parts(ms);
    match granularity {
        TimeGranularity::Year => format!("{year:04}"),
        TimeGranularity::Month => format!("{year:04}-{month:02}"),
        TimeGranularity::Day => format!("{year:04}-{month:02}-{day:02}"),
        TimeGranularity::Hour => format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}"),
    }
}

#[derive(Debug, Clone, Copy)]
enum TimeGranularity {
    Year,
    Month,
    Day,
    Hour,
}

impl TimeScale {
    /// Build a time scale. A zero-width domain expands by ±1 day.
    pub fn new(mut min: f64, mut max: f64, start: f64, end: f64) -> Self {
        if min > max {
            std::mem::swap(&mut min, &mut max);
        }
        if min == max {
            min -= DAY_MS;
            max += DAY_MS;
        }
        Self {
            min,
            max,
            start,
            end,
        }
    }

    /// Map epoch milliseconds to the range.
    pub fn map(&self, value: f64) -> f64 {
        let t = (value - self.min) / (self.max - self.min);
        self.start + t * (self.end - self.start)
    }

    /// Calendar ticks inside the domain: hour/day/month/year steps chosen by span, ~5 target.
    pub fn ticks(&self) -> Vec<(f64, String)> {
        let low = self.min;
        let high = self.max;
        let span = high - low;
        let mut ticks: Vec<(f64, String)> = Vec::new();
        if span <= 2.0 * DAY_MS {
            let steps = [
                15.0 * MINUTE_MS,
                30.0 * MINUTE_MS,
                HOUR_MS,
                2.0 * HOUR_MS,
                3.0 * HOUR_MS,
                6.0 * HOUR_MS,
                12.0 * HOUR_MS,
            ];
            let step = steps
                .iter()
                .copied()
                .find(|step| span / step <= 8.0)
                .unwrap_or(12.0 * HOUR_MS);
            let first = (low / step).ceil() as i64;
            let last = (high / step).floor() as i64;
            for index in first..=last {
                let value = index as f64 * step;
                if value >= low && value <= high {
                    ticks.push((value, time_label(value, TimeGranularity::Hour)));
                }
            }
        } else if span <= 90.0 * DAY_MS {
            let steps = [
                1.0 * DAY_MS,
                2.0 * DAY_MS,
                7.0 * DAY_MS,
                14.0 * DAY_MS,
                28.0 * DAY_MS,
            ];
            let step = steps
                .iter()
                .copied()
                .find(|step| span / step <= 8.0)
                .unwrap_or(28.0 * DAY_MS);
            let first = (low / step).ceil() as i64;
            let last = (high / step).floor() as i64;
            for index in first..=last {
                let value = index as f64 * step;
                if value >= low && value <= high {
                    ticks.push((value, time_label(value, TimeGranularity::Day)));
                }
            }
        } else if span <= 3.0 * 365.0 * DAY_MS {
            let month_step: u32 = if span <= 400.0 * DAY_MS {
                1
            } else if span <= 800.0 * DAY_MS {
                3
            } else {
                6
            };
            let start_day = (low / DAY_MS).floor() as i64;
            let (mut year, mut month, _) = civil_from_days(start_day);
            let mut cursor = days_from_civil(year, month, 1) as f64 * DAY_MS;
            while cursor < low {
                month += 1;
                if month > 12 {
                    month = 1;
                    year += 1;
                }
                cursor = days_from_civil(year, month, 1) as f64 * DAY_MS;
            }
            loop {
                if cursor > high {
                    break;
                }
                if ((month as i64 - 1) / month_step as i64) * month_step as i64 + 1 == month as i64
                {
                    ticks.push((cursor, time_label(cursor, TimeGranularity::Month)));
                }
                month += month_step;
                while month > 12 {
                    month -= 12;
                    year += 1;
                }
                cursor = days_from_civil(year, month, 1) as f64 * DAY_MS;
            }
        } else {
            let years_span = span / (365.25 * DAY_MS);
            let step = [1_i64, 2, 5, 10, 20, 50, 100]
                .iter()
                .copied()
                .find(|step| years_span / (*step as f64) <= 8.0)
                .unwrap_or(100);
            let start_day = (low / DAY_MS).floor() as i64;
            let (mut year, _, _) = civil_from_days(start_day);
            let mut cursor = days_from_civil(year, 1, 1) as f64 * DAY_MS;
            while cursor < low || year.rem_euclid(step) != 0 {
                year += 1;
                cursor = days_from_civil(year, 1, 1) as f64 * DAY_MS;
            }
            while cursor <= high {
                ticks.push((cursor, time_label(cursor, TimeGranularity::Year)));
                year += step;
                cursor = days_from_civil(year, 1, 1) as f64 * DAY_MS;
            }
        }
        if ticks.is_empty() {
            ticks.push((low, time_label(low, TimeGranularity::Day)));
            if high != low {
                ticks.push((high, time_label(high, TimeGranularity::Day)));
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
    /// Optional non-negative weights per domain entry; weighted bands fill the whole range
    /// contiguously (used by the v2 pie B category-weight layout).
    pub weights: Option<Vec<f64>>,
    /// Fraction of each band step occupied by the band (default [`BAND_OCCUPANCY`]; weighted
    /// bands default to 1.0 so pie slices touch).
    pub occupancy: f64,
    /// Optional explicit normalised `0..=1` intervals per category (unequal widths/gaps).
    pub intervals: Option<Vec<(f64, f64)>>,
}

impl BandScale {
    pub fn new(domain: Vec<Datum>, start: f64, end: f64) -> Self {
        let labels = domain.iter().map(Datum::label).collect();
        Self {
            domain,
            labels,
            start,
            end,
            weights: None,
            occupancy: BAND_OCCUPANCY,
            intervals: None,
        }
    }

    /// Set the fraction of each band step occupied by the band (clamped to 0..=1).
    pub fn with_occupancy(mut self, occupancy: f64) -> Self {
        if occupancy.is_finite() {
            self.occupancy = occupancy.clamp(0.0, 1.0);
        }
        self
    }

    /// Use explicit normalised `0..=1` intervals per category instead of computed slots.
    pub fn with_intervals(mut self, intervals: Vec<(f64, f64)>) -> Self {
        if intervals.len() == self.domain.len() {
            self.intervals = Some(intervals);
        }
        self
    }

    /// Build a band scale whose bands are weighted by `weights` (one per domain entry). The
    /// weights are normalised to the full range without padding, so weighted bands are contiguous.
    pub fn weighted(domain: Vec<Datum>, mut weights: Vec<f64>, start: f64, end: f64) -> Self {
        let labels = domain.iter().map(Datum::label).collect();
        if weights.len() != domain.len()
            || weights
                .iter()
                .any(|weight| !weight.is_finite() || *weight < 0.0)
            || weights.iter().sum::<f64>() <= 0.0
        {
            return Self {
                domain,
                labels,
                start,
                end,
                weights: None,
                occupancy: BAND_OCCUPANCY,
                intervals: None,
            };
        }
        let total: f64 = weights.iter().sum();
        for weight in &mut weights {
            *weight /= total;
        }
        Self {
            domain,
            labels,
            start,
            end,
            weights: Some(weights),
            occupancy: 1.0,
            intervals: None,
        }
    }

    /// Distance between consecutive category origins.
    pub fn step(&self) -> f64 {
        if self.domain.is_empty() {
            return 0.0;
        }
        (self.end - self.start) / self.domain.len() as f64
    }

    /// Width of one band (its step times the occupancy fraction; explicit intervals use their
    /// average width).
    pub fn bandwidth(&self) -> f64 {
        if let Some(intervals) = &self.intervals
            && !intervals.is_empty()
        {
            let total: f64 = intervals.iter().map(|(a, b)| (b - a).max(0.0)).sum();
            return (self.end - self.start) * total / intervals.len() as f64;
        }
        self.step() * self.occupancy
    }

    fn pad(&self) -> f64 {
        (self.step() - self.bandwidth()) / 2.0
    }

    /// The band's two edges for an index (raw range direction; can be descending on y).
    pub fn band_at(&self, index: usize) -> Option<(f64, f64)> {
        if index >= self.domain.len() {
            return None;
        }
        if let Some(intervals) = &self.intervals {
            let (a, b) = *intervals.get(index)?;
            let span = self.end - self.start;
            return Some((self.start + a * span, self.start + b * span));
        }
        if let Some(weights) = &self.weights {
            let prefix: f64 = weights.iter().take(index).sum();
            let width = weights[index];
            let span = self.end - self.start;
            let slot_start = self.start + prefix * span;
            let slot = width * span;
            let inset = slot * (1.0 - self.occupancy) / 2.0;
            let a = slot_start + inset;
            let b = a + slot * self.occupancy;
            return Some((a, b));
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
