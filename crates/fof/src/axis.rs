//! v2 axis primitives: continuous scale transforms and category-axis layout
//! (PLAN-v2.md §2). These are pure geometry/layout types; the v2 scene engine will consume
//! them once the old mark renderer is replaced.

use std::fmt;

/// A monotone transform on a continuous position axis. It changes only the positional mapping;
/// data values, tooltips and statistics keep their original values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleTransform {
    Identity,
    Log,
    Sqrt,
}

impl ScaleTransform {
    /// Apply the transform to a raw data value.
    pub fn apply(self, value: f64) -> Result<f64, AxisError> {
        if !value.is_finite() {
            return Err(AxisError::NonFinite("value"));
        }
        let mapped = match self {
            Self::Identity => value,
            Self::Log => {
                if value <= 0.0 {
                    return Err(AxisError::LogRequiresPositive);
                }
                value.ln()
            }
            Self::Sqrt => {
                if value < 0.0 {
                    return Err(AxisError::SqrtRequiresNonNegative);
                }
                value.sqrt()
            }
        };
        if !mapped.is_finite() {
            return Err(AxisError::NonFinite("mapped value"));
        }
        Ok(mapped)
    }

    /// Invert a transformed value back to data space.
    pub fn invert(self, mapped: f64) -> Result<f64, AxisError> {
        if !mapped.is_finite() {
            return Err(AxisError::NonFinite("mapped value"));
        }
        let value = match self {
            Self::Identity => mapped,
            Self::Log => mapped.exp(),
            Self::Sqrt => {
                if mapped < 0.0 {
                    return Err(AxisError::SqrtRequiresNonNegative);
                }
                mapped * mapped
            }
        };
        if !value.is_finite() {
            return Err(AxisError::NonFinite("value"));
        }
        Ok(value)
    }

    /// Whether two raw values map to the same ordered relationship.
    pub fn is_monotone(self) -> bool {
        matches!(self, Self::Identity | Self::Log | Self::Sqrt)
    }
}

/// A continuous position axis: raw data domain, monotone scale transform and output range.
/// A domain containing negative values naturally maps zero to an inner position (the polar
/// "zero ring" is the same mapping with range `0..1`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContinuousAxis {
    pub domain: (f64, f64),
    pub transform: ScaleTransform,
    pub range: (f64, f64),
}

impl ContinuousAxis {
    pub fn new(
        domain: (f64, f64),
        transform: ScaleTransform,
        range: (f64, f64),
    ) -> Result<Self, AxisError> {
        if !domain.0.is_finite() || !domain.1.is_finite() {
            return Err(AxisError::NonFinite("domain"));
        }
        if domain.0 >= domain.1 {
            return Err(AxisError::InvalidDomain);
        }
        if !range.0.is_finite() || !range.1.is_finite() {
            return Err(AxisError::NonFinite("range"));
        }
        if range.0 == range.1 {
            return Err(AxisError::ZeroWidthRange);
        }
        let start = transform.apply(domain.0)?;
        let end = transform.apply(domain.1)?;
        if start >= end {
            return Err(AxisError::InvalidDomain);
        }
        Ok(Self {
            domain,
            transform,
            range,
        })
    }

    /// Map a raw value into the output range (for example pixels or a polar 0..1 radius).
    pub fn map(&self, value: f64) -> Result<f64, AxisError> {
        let start = self.transform.apply(self.domain.0)?;
        let end = self.transform.apply(self.domain.1)?;
        let mapped = self.transform.apply(value)?;
        let fraction = (mapped - start) / (end - start);
        if !fraction.is_finite() {
            return Err(AxisError::NonFinite("mapped fraction"));
        }
        let position = self.range.0 + fraction * (self.range.1 - self.range.0);
        if !position.is_finite() {
            return Err(AxisError::NonFinite("position"));
        }
        Ok(position)
    }

    /// Invert an output position back to a raw data value.
    pub fn invert(&self, position: f64) -> Result<f64, AxisError> {
        if !position.is_finite() {
            return Err(AxisError::NonFinite("position"));
        }
        let fraction = (position - self.range.0) / (self.range.1 - self.range.0);
        let start = self.transform.apply(self.domain.0)?;
        let end = self.transform.apply(self.domain.1)?;
        let mapped = start + fraction * (end - start);
        self.transform.invert(mapped)
    }

    /// Position of raw zero when zero is inside the domain (the polar zero ring).
    pub fn zero_position(&self) -> Result<Option<f64>, AxisError> {
        if self.domain.0 > 0.0 || self.domain.1 < 0.0 {
            return Ok(None);
        }
        match self.map(0.0) {
            Ok(position) => Ok(Some(position)),
            Err(AxisError::LogRequiresPositive) => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// Spacing rule for a category axis. Intervals are normalised to `0..=1` on the axis.
#[derive(Debug, Clone, PartialEq)]
pub enum CategorySpacing {
    /// Equal contiguous bands.
    Equal,
    /// One non-negative width weight per category; widths are proportional to the weights.
    Weights(Vec<f64>),
    /// Explicit, non-overlapping intervals per category (gaps and unequal widths allowed).
    Intervals(Vec<(f64, f64)>),
}

/// A category-axis layout: how many sub-slots a category is split into (dodge) and how the
/// category intervals are spaced.
#[derive(Debug, Clone, PartialEq)]
pub struct CategoryLayout {
    pub spacing: CategorySpacing,
    /// Number of equal sub-slots per category. `1` means no subdivision.
    pub subdivisions: usize,
}

impl CategoryLayout {
    /// Equal bands with no subdivision.
    pub fn equal() -> Self {
        Self {
            spacing: CategorySpacing::Equal,
            subdivisions: 1,
        }
    }

    /// Weighted bands with no subdivision (the canonical pie layout when the weights are the
    /// category values).
    pub fn weighted(weights: Vec<f64>) -> Self {
        Self {
            spacing: CategorySpacing::Weights(weights),
            subdivisions: 1,
        }
    }

    /// Split every category interval into `subdivisions` equal sub-slots (dodge).
    pub fn subdivide(&self, subdivisions: usize) -> Result<Self, AxisError> {
        if subdivisions == 0 {
            return Err(AxisError::InvalidSubdivision);
        }
        Ok(Self {
            spacing: self.spacing.clone(),
            subdivisions,
        })
    }

    /// Compute all category/sub-slot intervals. The result is ordered by category, then slot.
    pub fn intervals(&self, categories: usize) -> Result<Vec<CategorySlot>, AxisError> {
        if self.subdivisions == 0 {
            return Err(AxisError::InvalidSubdivision);
        }
        let base = self.base_intervals(categories)?;
        let mut out = Vec::with_capacity(base.len() * self.subdivisions);
        for (category_index, (start, end)) in base.into_iter().enumerate() {
            let width = end - start;
            for slot in 0..self.subdivisions {
                let sub_start = start + width * slot as f64 / self.subdivisions as f64;
                let sub_end = start + width * (slot + 1) as f64 / self.subdivisions as f64;
                out.push(CategorySlot {
                    category: category_index,
                    slot,
                    subdivisions: self.subdivisions,
                    start: sub_start,
                    end: sub_end,
                });
            }
        }
        Ok(out)
    }

    fn base_intervals(&self, categories: usize) -> Result<Vec<(f64, f64)>, AxisError> {
        if categories == 0 {
            return match &self.spacing {
                CategorySpacing::Weights(weights) if !weights.is_empty() => {
                    Err(AxisError::WeightCountMismatch)
                }
                CategorySpacing::Intervals(intervals) if !intervals.is_empty() => {
                    Err(AxisError::IntervalCountMismatch)
                }
                _ => Ok(Vec::new()),
            };
        }
        match &self.spacing {
            CategorySpacing::Equal => {
                let width = 1.0 / categories as f64;
                Ok((0..categories)
                    .map(|index| {
                        let start = index as f64 * width;
                        (start, start + width)
                    })
                    .collect())
            }
            CategorySpacing::Weights(weights) => {
                if weights.len() != categories {
                    return Err(AxisError::WeightCountMismatch);
                }
                let mut total = 0.0;
                for (index, weight) in weights.iter().enumerate() {
                    if !weight.is_finite() {
                        return Err(AxisError::NonFiniteWeight(index));
                    }
                    if *weight < 0.0 {
                        return Err(AxisError::NegativeWeight(index));
                    }
                    total += *weight;
                }
                if !total.is_finite() || total <= 0.0 {
                    return Err(AxisError::ZeroWeightSum);
                }
                let mut intervals = Vec::with_capacity(categories);
                let mut cursor = 0.0;
                for weight in weights {
                    let width = weight / total;
                    intervals.push((cursor, cursor + width));
                    cursor += width;
                }
                Ok(intervals)
            }
            CategorySpacing::Intervals(intervals) => {
                if intervals.len() != categories {
                    return Err(AxisError::IntervalCountMismatch);
                }
                let mut previous_end = 0.0;
                for (index, (start, end)) in intervals.iter().enumerate() {
                    if !start.is_finite() || !end.is_finite() {
                        return Err(AxisError::NonFiniteInterval(index));
                    }
                    if *start < 0.0 || *end > 1.0 {
                        return Err(AxisError::IntervalOutOfRange(index));
                    }
                    if start > end {
                        return Err(AxisError::IntervalReversed(index));
                    }
                    if index > 0 && *start < previous_end - 1e-12 {
                        return Err(AxisError::IntervalOverlap(index));
                    }
                    previous_end = *end;
                }
                Ok(intervals.clone())
            }
        }
    }
}

/// One category/sub-slot interval on a normalised category axis (`0..=1`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CategorySlot {
    pub category: usize,
    pub slot: usize,
    pub subdivisions: usize,
    pub start: f64,
    pub end: f64,
}

impl CategorySlot {
    pub fn center(self) -> f64 {
        (self.start + self.end) * 0.5
    }

    pub fn width(self) -> f64 {
        self.end - self.start
    }
}

/// Axis-transform or category-layout error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AxisError {
    NonFinite(&'static str),
    InvalidDomain,
    ZeroWidthRange,
    LogRequiresPositive,
    SqrtRequiresNonNegative,
    InvalidSubdivision,
    WeightCountMismatch,
    IntervalCountMismatch,
    NonFiniteWeight(usize),
    NegativeWeight(usize),
    ZeroWeightSum,
    NonFiniteInterval(usize),
    IntervalOutOfRange(usize),
    IntervalReversed(usize),
    IntervalOverlap(usize),
}

impl fmt::Display for AxisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite(name) => write!(f, "{name} must be finite"),
            Self::InvalidDomain => {
                write!(f, "continuous domain must increase and be positive for log")
            }
            Self::ZeroWidthRange => write!(f, "continuous output range must have non-zero width"),
            Self::LogRequiresPositive => write!(f, "log transform requires positive values"),
            Self::SqrtRequiresNonNegative => {
                write!(f, "sqrt transform requires non-negative values")
            }
            Self::InvalidSubdivision => write!(f, "subdivisions must be at least 1"),
            Self::WeightCountMismatch => write!(f, "weight count must match category count"),
            Self::IntervalCountMismatch => write!(f, "interval count must match category count"),
            Self::NonFiniteWeight(index) => write!(f, "weight {index} must be finite"),
            Self::NegativeWeight(index) => write!(f, "weight {index} must be non-negative"),
            Self::ZeroWeightSum => write!(f, "at least one category weight must be positive"),
            Self::NonFiniteInterval(index) => write!(f, "interval {index} must be finite"),
            Self::IntervalOutOfRange(index) => {
                write!(f, "interval {index} must lie within 0..=1")
            }
            Self::IntervalReversed(index) => {
                write!(f, "interval {index} start must not exceed end")
            }
            Self::IntervalOverlap(index) => write!(f, "interval {index} overlaps its predecessor"),
        }
    }
}

impl std::error::Error for AxisError {}
