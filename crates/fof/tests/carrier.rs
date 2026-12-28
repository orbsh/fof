//! Carrier tests (ADR 0012): JSON text and framed acc binary round trips.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Brush, Color, DataDelta, LayoutAxis, Mark, ReaderState, SeriesOverride, Spec, StackMode,
};
use serde_json::json;

fn examples() -> Vec<Spec> {
    [
        include_str!("../../../examples/bar.json"),
        include_str!("../../../examples/line-series.json"),
        include_str!("../../../examples/aggregate.json"),
    ]
    .into_iter()
    .map(|text| serde_json::from_str(text).unwrap())
    .collect()
}

fn sample_state() -> ReaderState {
    ReaderState {
        coordinate: Some(fof::Coordinate::Cartesian),
        mark: Some(Mark::Point),
        stack: Some(StackMode::Off),
        fill: None,
        stroke: None,
        selection: vec!["r1".to_string()],
        hover: Some("r2".to_string()),
        focus: None,
        brush: Some(Brush {
            axis: LayoutAxis::Y,
            min: 1.0,
            max: 2.0,
        }),
        hidden_series: vec!["west".to_string()],
        overrides: vec![SeriesOverride {
            series: "east".to_string(),
            color: Some(Color::rgba(1, 2, 3, 200)),
            mark: None,
        }],
        zoom: Some(fof::AxisZoom {
            x: Some(fof::AxisRange { min: 0.0, max: 5.0 }),
            y: None,
        }),
    }
}

#[cfg(feature = "json")]
#[test]
fn json_carrier_round_trips_spec_state_data_and_delta() {
    for spec in examples() {
        let text = fof::spec_to_json(&spec).unwrap();
        assert!(!text.contains(": "), "compact JSON: {text}");
        let back = fof::spec_from_json(&text).unwrap();
        assert_eq!(back, spec);
    }
    let state = sample_state();
    let text = fof::state_to_json(&state).unwrap();
    assert_eq!(fof::state_from_json(&text).unwrap(), state);
    let delta: DataDelta = serde_json::from_value(json!({
        "append": [{"id": "r9", "fields": {"month": "Mar", "sales": 5}}],
        "remove": ["r1"]
    }))
    .unwrap();
    let text = fof::delta_to_json(&delta).unwrap();
    assert_eq!(fof::delta_from_json(&text).unwrap(), delta);
    let data = examples()[0].data.clone();
    let text = fof::data_to_json(&data).unwrap();
    assert_eq!(fof::data_from_json(&text).unwrap(), data);
    let color = Color::rgba(9, 8, 7, 6);
    assert_eq!(
        fof::color_from_json(&fof::color_to_json(&color).unwrap()).unwrap(),
        color
    );
    let bad = fof::spec_from_json("{not json");
    assert!(bad.is_err());
}

#[cfg(feature = "acc-carrier")]
#[test]
fn acc_carrier_round_trips_spec_state_data_delta_and_color() {
    for spec in examples() {
        let bytes = fof::encode_spec(&spec).unwrap();
        assert_eq!(bytes[0], acc::VERSION);
        let back = fof::decode_spec(&bytes).unwrap();
        assert_eq!(back, spec);
    }
    let state = sample_state();
    let bytes = fof::encode_state(&state).unwrap();
    assert_eq!(fof::decode_state(&bytes).unwrap(), state);
    let delta: DataDelta = serde_json::from_value(json!({
        "append": [{"id": "r9", "fields": {"month": "Mar", "sales": 5}}],
        "update": [{"id": "r1", "fields": {"month": "Jan", "sales": 13}}],
        "remove": ["r2"]
    }))
    .unwrap();
    let bytes = fof::encode_delta(&delta).unwrap();
    assert_eq!(fof::decode_delta(&bytes).unwrap(), delta);
    let data = examples()[0].data.clone();
    let bytes = fof::encode_data(&data).unwrap();
    assert_eq!(fof::decode_data(&bytes).unwrap(), data);
    let color = Color::rgba(9, 8, 7, 6);
    assert_eq!(
        fof::decode_color(&fof::encode_color(&color).unwrap()).unwrap(),
        color
    );
    assert!(fof::decode_spec(&[9, 9, 9]).is_err());
    assert!(fof::decode_spec(&[]).is_err());
}
