//! v2 data carriers: columnar JSON (ADR 0112) and schema-bearing acc TypedRecords.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Data, Row};
use serde_json::json;

fn sample_data() -> Data {
    Data {
        rows: vec![
            Row {
                id: "r1".to_string(),
                fields: fof::Value::Map(vec![
                    ("month".to_string(), fof::Value::Str("Jan".to_string())),
                    ("sales".to_string(), fof::Value::Int(12)),
                    ("active".to_string(), fof::Value::Bool(true)),
                ]),
            },
            Row {
                id: "r2".to_string(),
                fields: fof::Value::Map(vec![
                    ("month".to_string(), fof::Value::Str("Feb".to_string())),
                    ("sales".to_string(), fof::Value::Float(18.5)),
                    ("active".to_string(), fof::Value::Bool(false)),
                    ("note".to_string(), fof::Value::Str("x".to_string())),
                ]),
            },
            Row {
                id: "r3".to_string(),
                fields: fof::Value::Map(vec![
                    ("month".to_string(), fof::Value::Str("Mar".to_string())),
                    ("sales".to_string(), fof::Value::Null),
                    ("active".to_string(), fof::Value::Bool(true)),
                    ("note".to_string(), fof::Value::Null),
                ]),
            },
        ],
    }
}

#[cfg(feature = "json")]
#[test]
fn json_data_is_columnar_and_accepts_legacy_rows() {
    let data = sample_data();
    let text = fof::data_to_json(&data).unwrap();
    assert!(text.contains("\"ids\":[\"r1\",\"r2\",\"r3\"]"), "{text}");
    assert!(text.contains("\"columns\":{"), "{text}");
    assert!(!text.contains("\"rows\""), "{text}");
    assert!(text.contains("\"missing\":{\"note\":[0]}"), "{text}");
    assert_eq!(fof::data_from_json(&text).unwrap(), data);

    let legacy = json!({
        "rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 12}},
            {"id": "r2", "fields": {"month": "Feb", "sales": 18}}
        ]
    });
    let parsed: Data = serde_json::from_value(legacy).unwrap();
    assert_eq!(parsed.rows.len(), 2);
    assert_eq!(parsed.rows[0].id, "r1");

    let bad = json!({"ids": ["r1"], "columns": {"month": ["Jan", "Feb"]}});
    assert!(serde_json::from_value::<Data>(bad).is_err());

    let delta = fof::DataDelta {
        append: vec![data.rows[0].clone()],
        update: vec![data.rows[1].clone()],
        remove: vec!["r9".to_string()],
    };
    let text = fof::delta_to_json(&delta).unwrap();
    assert!(text.contains("\"append\":{\"ids\":"), "{text}");
    assert!(text.contains("\"update\":{\"ids\":"), "{text}");
    assert_eq!(fof::delta_from_json(&text).unwrap(), delta);
    let legacy_delta: fof::DataDelta = serde_json::from_value(json!({
        "append": [{"id": "r9", "fields": {"month": "Mar", "sales": 5}}],
        "remove": ["r1"]
    }))
    .unwrap();
    assert_eq!(legacy_delta.append.len(), 1);
}

#[cfg(feature = "acc-carrier")]
#[test]
fn acc_data_is_schema_bearing_typed_records() {
    let mut data = sample_data();
    if let fof::Value::Map(pairs) = &mut data.rows[0].fields {
        pairs.push((
            "unbound_metric".to_string(),
            fof::Value::Float(1.5),
        ));
    }
    let bytes = fof::encode_data(&data).unwrap();
    let back = fof::decode_data(&bytes).unwrap();
    assert_eq!(back, data);
    let needle = b"unbound_metric";
    let occurrences = bytes.windows(needle.len()).filter(|w| *w == needle).count();
    assert_eq!(occurrences, 1, "field name should appear once in the schema header");

    let spec = fof::Spec {
        coordinate: fof::Coordinate::Cartesian,
        data,
        transforms: Vec::new(),
        series: None,
        presentation: Default::default(),
        interaction: Default::default(),
        mark: fof::Mark::Point,
        encoding: fof::Encoding {
            x: fof::Channel {
                field: "month".to_string(),
                scale: fof::ScaleType::Band,
            },
            y: fof::Channel {
                field: "sales".to_string(),
                scale: fof::ScaleType::Linear,
            },
            color: None,
            size: None,
            shape: None,
            text: None,
        },
        line: Default::default(),
        axis_layout: None,
    };
    let bytes = fof::encode_spec(&spec).unwrap();
    assert_eq!(fof::decode_spec(&bytes).unwrap(), spec);
}

#[cfg(feature = "acc-carrier")]
#[test]
fn acc_mixed_numeric_column_coerces_to_f64() {
    let data = Data {
        rows: vec![
            Row {
                id: "r1".to_string(),
                fields: fof::Value::Map(vec![("value".to_string(), fof::Value::Int(1))]),
            },
            Row {
                id: "r2".to_string(),
                fields: fof::Value::Map(vec![("value".to_string(), fof::Value::Float(2.5))]),
            },
        ],
    };
    let bytes = fof::encode_data(&data).unwrap();
    let back = fof::decode_data(&bytes).unwrap();
    for row in &back.rows {
        let fof::Value::Map(pairs) = &row.fields else {
            panic!("fields must be a map");
        };
        assert!(matches!(
            pairs.iter().find(|(key, _)| key == "value").map(|(_, value)| value),
            Some(fof::Value::Float(_))
        ));
    }
}
