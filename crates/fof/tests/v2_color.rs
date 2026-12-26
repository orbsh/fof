//! V2-1 colour foundation tests.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, ColorScheme, ColorSchemeError, HighlightKind, HueRange, Oklch};
use serde_json::json;

fn approx(left: f64, right: f64, tolerance: f64) {
    assert!(
        (left - right).abs() < tolerance,
        "{left} vs {right} (tolerance {tolerance})"
    );
}

#[test]
fn oklch_round_trips_mid_range_and_gamut_maps_extremes() {
    let source = Oklch::new(0.68, 0.06, 40.0);
    let color = source.to_color();
    assert_eq!(color.a, 255);
    let parsed = Oklch::from_color(color);
    approx(parsed.l, source.l, 0.01);
    approx(parsed.c, source.c, 0.01);
    approx(parsed.h, source.h, 2.0);

    let extreme = Oklch::new(0.7, 2.0, 140.0).to_color();
    let parsed_extreme = Oklch::from_color(extreme);
    assert!((0.0..=1.0).contains(&parsed_extreme.l));
    assert!(parsed_extreme.c < 0.5);
    assert_eq!(extreme.a, 255);
}

#[test]
fn category_colours_are_stable_deterministic_and_sorted_independent() {
    let scheme = ColorScheme::morandi();
    let forward = scheme.category_colors(["A", "B", "C"]).unwrap();
    let reversed = scheme.category_colors(["C", "B", "A"]).unwrap();
    assert_eq!(forward, reversed);
    assert_eq!(forward.len(), 3);
    let unique: std::collections::BTreeSet<(u8, u8, u8, u8)> = forward
        .values()
        .map(|color| (color.r, color.g, color.b, color.a))
        .collect();
    assert_eq!(unique.len(), 3);
    assert_eq!(ColorScheme::slot_count(3), 4);
    assert_eq!(ColorScheme::slot_count(0), 0);
    assert_eq!(ColorScheme::slot_count(1), 1);
    assert_eq!(ColorScheme::slot_count(4), 4);
    assert_eq!(ColorScheme::slot_count(5), 8);

    for color in forward.values() {
        let oklch = Oklch::from_color(*color);
        approx(oklch.l, scheme.lightness, 0.02);
        assert!(oklch.c <= scheme.chroma + 0.02);
    }

    let four = scheme.category_colors(["A", "B", "C", "D"]).unwrap();
    let five = scheme.category_colors(["A", "B", "C", "D", "E"]).unwrap();
    assert_ne!(four["A"], five["A"]);
}

#[test]
fn pinned_category_colours_bypass_slots_and_lc_limits() {
    let mut scheme = ColorScheme::morandi();
    let base = scheme.category_colors(["B", "C"]).unwrap();
    let pinned = Color::rgb(255, 0, 128);
    scheme.overrides.insert("A".to_string(), pinned);
    let mixed = scheme.category_colors(["A", "B", "C"]).unwrap();
    assert_eq!(mixed["A"], pinned);
    assert_eq!(mixed["B"], base["B"]);
    assert_eq!(mixed["C"], base["C"]);
    assert_eq!(mixed.len(), 3);
}

#[test]
fn hue_range_does_not_wrap_and_duplicate_auto_colours_fail() {
    let mut scheme = ColorScheme::morandi();
    scheme.hue_range = HueRange::new(30.0, 60.0);
    let colors = scheme.category_colors(["A", "B", "C"]).unwrap();
    for color in colors.values() {
        let hue = Oklch::from_color(*color).h;
        assert!((28.0..=62.0).contains(&hue), "hue {hue} outside range");
    }

    scheme.hue_range = HueRange::new(30.0, 30.000_001);
    assert_eq!(
        scheme.category_colors(["A", "B"]).unwrap_err(),
        ColorSchemeError::TooNarrowHueRange
    );
}

#[test]
fn data_colour_interpolates_endpoints_and_highlights_change_only_lc() {
    let scheme = ColorScheme::morandi();
    assert_eq!(scheme.data_color(0.0).unwrap(), scheme.data.low.to_color());
    assert_eq!(scheme.data_color(1.0).unwrap(), scheme.data.high.to_color());
    assert_eq!(
        scheme.data_color(f64::NAN).unwrap_err(),
        ColorSchemeError::NonFinite("t")
    );

    let base = Color {
        r: 100,
        g: 150,
        b: 200,
        a: 128,
    };
    let hover = scheme.highlight(base, HighlightKind::Hover).unwrap();
    assert_eq!(hover.a, 128);
    assert_ne!(hover, base);
    let base_lch = Oklch::from_color(base);
    let hover_lch = Oklch::from_color(hover);
    approx(hover_lch.h, base_lch.h, 2.0);
    assert!(hover_lch.l > base_lch.l);
}

#[test]
fn invalid_scheme_configuration_is_reported() {
    let mut scheme = ColorScheme::morandi();
    scheme.chroma = -0.1;
    assert_eq!(
        scheme.validate().unwrap_err(),
        ColorSchemeError::NegativeChroma("chroma")
    );
    scheme = ColorScheme::morandi();
    scheme.hue_range = HueRange::new(300.0, 20.0);
    assert_eq!(
        scheme.validate().unwrap_err(),
        ColorSchemeError::InvalidHueRange("hue_range")
    );
    let round_trip: ColorScheme =
        serde_json::from_value(serde_json::to_value(ColorScheme::morandi()).unwrap()).unwrap();
    assert_eq!(round_trip, ColorScheme::morandi());
    let json_value = json!({"lightness": 0.68});
    assert!(serde_json::from_value::<ColorScheme>(json_value).is_err());
}

#[test]
fn scheme_helpers_adjust_global_settings_and_pin_categories() {
    let scheme = ColorScheme::morandi()
        .with_lightness(0.66)
        .with_chroma(0.07)
        .with_category_override("A", Color::rgba(10, 20, 30, 255));
    assert!((scheme.lightness - 0.66).abs() < 1e-9);
    assert!((scheme.chroma - 0.07).abs() < 1e-9);
    assert_eq!(
        scheme.overrides.get("A"),
        Some(&Color::rgba(10, 20, 30, 255))
    );
    let mut cleared = scheme.clone();
    assert!(cleared.clear_category_override("A"));
    assert!(!cleared.clear_category_override("A"));
    cleared.set_category_override("B", Color::rgba(1, 2, 3, 255));
    assert_eq!(cleared.overrides["B"], Color::rgba(1, 2, 3, 255));
}
