//! v2 colour foundation: OKLCH values, the global colour scheme, deterministic category
//! colours and OKLCH-derived highlight colours (PLAN-v2.md §3).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::scene::Color;

/// An OKLCH colour: perceptual lightness `L` (0..1), chroma `C` (>= 0) and hue angle `H` in
/// degrees. Conversion to the sRGB [`Color`] token gamut-maps by reducing chroma only.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Oklch {
    pub l: f64,
    pub c: f64,
    pub h: f64,
}

impl Oklch {
    pub const fn new(l: f64, c: f64, h: f64) -> Self {
        Self { l, c, h }
    }

    /// Convert to an opaque sRGB colour, reducing chroma until it fits the sRGB gamut.
    pub fn to_color(self) -> Color {
        self.to_color_with_alpha(255)
    }

    /// Convert to sRGB preserving the given alpha byte.
    pub fn to_color_with_alpha(self, alpha: u8) -> Color {
        let l = if self.l.is_finite() {
            self.l.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let c = if self.c.is_finite() {
            self.c.max(0.0)
        } else {
            0.0
        };
        let h = if self.h.is_finite() { self.h } else { 0.0 };
        let h_rad = h.to_radians();

        let mut rgb = oklab_to_linear_srgb(l, h_rad.cos() * c, h_rad.sin() * c);
        if !in_gamut(rgb) {
            let mut low = 0.0_f64;
            let mut high = c;
            for _ in 0..32 {
                let mid = (low + high) * 0.5;
                let candidate = oklab_to_linear_srgb(l, mid * h_rad.cos(), mid * h_rad.sin());
                if in_gamut(candidate) {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            rgb = oklab_to_linear_srgb(l, low * h_rad.cos(), low * h_rad.sin());
        }
        let r = encode_srgb(rgb.0);
        let g = encode_srgb(rgb.1);
        let b = encode_srgb(rgb.2);
        Color { r, g, b, a: alpha }
    }

    /// Convert an sRGB colour token to OKLCH. The alpha byte is ignored.
    pub fn from_color(color: Color) -> Self {
        let r = decode_srgb(color.r);
        let g = decode_srgb(color.g);
        let b = decode_srgb(color.b);
        let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
        let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
        let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;
        let l_ = l.cbrt();
        let m_ = m.cbrt();
        let s_ = s.cbrt();
        let lightness = 0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_;
        let a = 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_;
        let bb = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_;
        let chroma = (a * a + bb * bb).sqrt();
        let mut hue = bb.atan2(a).to_degrees();
        if hue < 0.0 {
            hue += 360.0;
        }
        if chroma < 1e-9 {
            hue = 0.0;
        }
        Self {
            l: lightness,
            c: chroma,
            h: hue,
        }
    }
}

fn oklab_to_linear_srgb(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;
    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;
    (
        4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3,
        -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3,
        -0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3,
    )
}

fn in_gamut(rgb: (f64, f64, f64)) -> bool {
    const EPS: f64 = 1e-6;
    (0.0 - EPS..=1.0 + EPS).contains(&rgb.0)
        && (0.0 - EPS..=1.0 + EPS).contains(&rgb.1)
        && (0.0 - EPS..=1.0 + EPS).contains(&rgb.2)
}

fn decode_srgb(byte: u8) -> f64 {
    let value = f64::from(byte) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn encode_srgb(value: f64) -> u8 {
    let value = value.clamp(0.0, 1.0);
    let encoded = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round().clamp(0.0, 255.0) as u8
}

/// A non-wrapping hue interval in degrees: `start <= h <= end`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HueRange {
    pub start: f64,
    pub end: f64,
}

impl HueRange {
    pub const fn new(start: f64, end: f64) -> Self {
        Self { start, end }
    }

    pub const FULL: Self = Self {
        start: 0.0,
        end: 360.0,
    };

    fn validate(self, name: &'static str) -> Result<(), ColorSchemeError> {
        if !self.start.is_finite() || !self.end.is_finite() {
            return Err(ColorSchemeError::NonFinite(name));
        }
        if self.start < 0.0 || self.end > 360.0 || self.start >= self.end {
            return Err(ColorSchemeError::InvalidHueRange(name));
        }
        Ok(())
    }
}

/// Partial overrides of the global lightness/chroma/hue settings for one colour role.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lightness: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chroma: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hue_range: Option<HueRange>,
}

/// Continuous data-colour endpoints. Values in `0..=1` interpolate linearly in OKLCH.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataColorConfig {
    pub low: Oklch,
    pub high: Oklch,
}

/// A lightness/chroma delta applied to a base OKLCH colour for an interaction state.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LcDelta {
    pub lightness: f64,
    pub chroma: f64,
}

/// Derived highlight adjustments. Hue is kept from the base colour.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HighlightConfig {
    pub hover: LcDelta,
    pub focus: LcDelta,
    pub selected: LcDelta,
}

/// Interaction states with OKLCH-derived highlight colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighlightKind {
    Hover,
    Focus,
    Selected,
}

/// The global OKLCH colour scheme (PLAN-v2.md §3). Explicit `overrides` pin category colours
/// and bypass the automatic slot generator and its L/C limits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColorScheme {
    pub lightness: f64,
    pub chroma: f64,
    pub hue_range: HueRange,
    #[serde(default)]
    pub category: RoleOverride,
    pub data: DataColorConfig,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub overrides: BTreeMap<String, Color>,
    pub highlight: HighlightConfig,
}

/// A colour-scheme configuration or generation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorSchemeError {
    NonFinite(&'static str),
    LightnessOutOfRange(&'static str),
    NegativeChroma(&'static str),
    InvalidHueRange(&'static str),
    TooNarrowHueRange,
}

impl fmt::Display for ColorSchemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite(name) => write!(f, "{name} must be finite"),
            Self::LightnessOutOfRange(name) => write!(f, "{name} must be between 0 and 1"),
            Self::NegativeChroma(name) => write!(f, "{name} must be non-negative"),
            Self::InvalidHueRange(name) => {
                write!(f, "{name} must be a non-wrapping interval within 0..360")
            }
            Self::TooNarrowHueRange => {
                write!(
                    f,
                    "hue range is too narrow for the number of automatic categories"
                )
            }
        }
    }
}

impl std::error::Error for ColorSchemeError {}

impl ColorScheme {
    /// The default Morandi-like scheme: low chroma, mid lightness and a full hue circle.
    pub fn morandi() -> Self {
        Self {
            lightness: 0.68,
            chroma: 0.06,
            hue_range: HueRange::FULL,
            category: RoleOverride::default(),
            data: DataColorConfig {
                low: Oklch::new(0.84, 0.035, 230.0),
                high: Oklch::new(0.48, 0.10, 280.0),
            },
            overrides: BTreeMap::new(),
            highlight: HighlightConfig {
                hover: LcDelta {
                    lightness: 0.08,
                    chroma: 0.02,
                },
                focus: LcDelta {
                    lightness: 0.12,
                    chroma: 0.03,
                },
                selected: LcDelta {
                    lightness: -0.10,
                    chroma: -0.01,
                },
            },
        }
    }

    /// Validate all finite/range constraints of the scheme and its overrides.
    /// Copy of this scheme with a different global lightness.
    pub fn with_lightness(mut self, lightness: f64) -> Self {
        self.lightness = lightness;
        self
    }

    /// Copy of this scheme with a different global chroma.
    pub fn with_chroma(mut self, chroma: f64) -> Self {
        self.chroma = chroma;
        self
    }

    /// Pin one category name to an explicit colour, bypassing automatic slot generation.
    pub fn set_category_override(&mut self, category: impl Into<String>, color: Color) {
        self.overrides.insert(category.into(), color);
    }

    /// Remove an explicit category pin, returning whether one existed.
    pub fn clear_category_override(&mut self, category: &str) -> bool {
        self.overrides.remove(category).is_some()
    }

    /// Copy of this scheme with one category explicitly pinned.
    pub fn with_category_override(mut self, category: impl Into<String>, color: Color) -> Self {
        self.set_category_override(category, color);
        self
    }

    pub fn validate(&self) -> Result<(), ColorSchemeError> {
        validate_lightness(self.lightness, "lightness")?;
        validate_chroma(self.chroma, "chroma")?;
        self.hue_range.validate("hue_range")?;
        if let Some(value) = self.category.lightness {
            validate_lightness(value, "category.lightness")?;
        }
        if let Some(value) = self.category.chroma {
            validate_chroma(value, "category.chroma")?;
        }
        if let Some(range) = self.category.hue_range {
            range.validate("category.hue_range")?;
        }
        validate_oklch(self.data.low, "data.low")?;
        validate_oklch(self.data.high, "data.high")?;
        validate_delta(self.highlight.hover, "highlight.hover")?;
        validate_delta(self.highlight.focus, "highlight.focus")?;
        validate_delta(self.highlight.selected, "highlight.selected")?;
        Ok(())
    }

    /// Effective category lightness, chroma and hue range after category overrides.
    pub fn category_settings(&self) -> (f64, f64, HueRange) {
        (
            self.category.lightness.unwrap_or(self.lightness),
            self.category.chroma.unwrap_or(self.chroma),
            self.category.hue_range.unwrap_or(self.hue_range),
        )
    }

    /// Number of automatic hue slots for `count` categories: the smallest `2^n >= count`.
    pub fn slot_count(count: usize) -> usize {
        if count == 0 {
            0
        } else {
            count.next_power_of_two()
        }
    }

    /// Generate category colours for the given names.
    ///
    /// Names listed in [`Self::overrides`] return their pinned colour and do not take slots or
    /// participate in hashing. Remaining names are sorted lexicographically, hashed with a
    /// stable fixed-seed FNV-1a hash into `2^n` hue slots and linearly probed forward on
    /// collision. Slot centres lie inside the configured non-wrapping hue interval.
    pub fn category_colors<'a, I>(
        &self,
        names: I,
    ) -> Result<BTreeMap<String, Color>, ColorSchemeError>
    where
        I: IntoIterator<Item = &'a str>,
    {
        self.validate()?;
        let (lightness, chroma, hue_range) = self.category_settings();
        validate_lightness(lightness, "category lightness")?;
        validate_chroma(chroma, "category chroma")?;
        hue_range.validate("category hue_range")?;

        let requested: BTreeSet<String> = names.into_iter().map(str::to_string).collect();
        let auto_names: Vec<String> = requested
            .iter()
            .filter(|name| !self.overrides.contains_key(name.as_str()))
            .cloned()
            .collect();
        let slots = Self::slot_count(auto_names.len());
        let mut occupied = vec![false; slots];
        let mut generated = Vec::with_capacity(auto_names.len());
        let mut result = BTreeMap::new();
        if slots > 0 {
            let mask = slots - 1;
            for name in &auto_names {
                let mut slot = (fnv1a64(name.as_bytes()) as usize) & mask;
                while occupied[slot] {
                    slot = (slot + 1) & mask;
                }
                occupied[slot] = true;
                let center = hue_range.start
                    + (slot as f64 + 0.5) * (hue_range.end - hue_range.start) / slots as f64;
                let color = Oklch::new(lightness, chroma, center).to_color();
                if generated.contains(&color) {
                    return Err(ColorSchemeError::TooNarrowHueRange);
                }
                generated.push(color);
                result.insert(name.clone(), color);
            }
        }
        for name in &requested {
            if let Some(color) = self.overrides.get(name) {
                result.insert(name.clone(), *color);
            }
        }
        Ok(result)
    }

    /// Map a continuous value in `0..=1` to an OKLCH-interpolated sRGB colour.
    pub fn data_color(&self, t: f64) -> Result<Color, ColorSchemeError> {
        self.validate()?;
        if !t.is_finite() {
            return Err(ColorSchemeError::NonFinite("t"));
        }
        let t = t.clamp(0.0, 1.0);
        let low = self.data.low;
        let high = self.data.high;
        Ok(Oklch::new(
            lerp(low.l, high.l, t),
            lerp(low.c, high.c, t),
            lerp(low.h, high.h, t),
        )
        .to_color())
    }

    /// Derive a hover/focus/selected colour from any base colour by changing OKLCH L/C only,
    /// preserving hue and alpha.
    pub fn highlight(&self, base: Color, kind: HighlightKind) -> Result<Color, ColorSchemeError> {
        self.validate()?;
        let delta = match kind {
            HighlightKind::Hover => self.highlight.hover,
            HighlightKind::Focus => self.highlight.focus,
            HighlightKind::Selected => self.highlight.selected,
        };
        let oklch = Oklch::from_color(base);
        Ok(Oklch::new(
            (oklch.l + delta.lightness).clamp(0.0, 1.0),
            (oklch.c + delta.chroma).max(0.0),
            oklch.h,
        )
        .to_color_with_alpha(base.a))
    }
}

impl Default for ColorScheme {
    fn default() -> Self {
        Self::morandi()
    }
}

fn lerp(start: f64, end: f64, t: f64) -> f64 {
    start + (end - start) * t
}

fn validate_lightness(value: f64, name: &'static str) -> Result<(), ColorSchemeError> {
    if !value.is_finite() {
        return Err(ColorSchemeError::NonFinite(name));
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(ColorSchemeError::LightnessOutOfRange(name));
    }
    Ok(())
}

fn validate_chroma(value: f64, name: &'static str) -> Result<(), ColorSchemeError> {
    if !value.is_finite() {
        return Err(ColorSchemeError::NonFinite(name));
    }
    if value < 0.0 {
        return Err(ColorSchemeError::NegativeChroma(name));
    }
    Ok(())
}

fn validate_oklch(value: Oklch, name: &'static str) -> Result<(), ColorSchemeError> {
    if !value.l.is_finite() || !value.c.is_finite() || !value.h.is_finite() {
        return Err(ColorSchemeError::NonFinite(name));
    }
    if !(0.0..=1.0).contains(&value.l) {
        return Err(ColorSchemeError::LightnessOutOfRange(name));
    }
    if value.c < 0.0 {
        return Err(ColorSchemeError::NegativeChroma(name));
    }
    Ok(())
}

fn validate_delta(delta: LcDelta, name: &'static str) -> Result<(), ColorSchemeError> {
    if !delta.lightness.is_finite() || !delta.chroma.is_finite() {
        return Err(ColorSchemeError::NonFinite(name));
    }
    Ok(())
}

/// Fixed-seed 64-bit FNV-1a hash used for stable category hue slots.
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 14_695_981_039_346_656_037_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(1_099_511_628_211_u64);
    }
    hash
}
