//! Serialization carriers (ADR 0012): framed acc binary bytes and JSON text.
//!
//! The core is typed Rust values. Both carriers are optional features:
//! `acc-carrier` encodes the closed grammar and reader state as framed acc bytes
//! (`acc::encode_frame` with the `AccWire` declared layer; open row fields travel as `acc::Value`
//! in the generic value layer), `json` encodes the same values as compact JSON text.

/// Why a carrier could not encode or decode a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CarrierError {
    Encode(String),
    Decode(String),
}

impl std::fmt::Display for CarrierError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CarrierError::Encode(message) => write!(f, "encode: {message}"),
            CarrierError::Decode(message) => write!(f, "decode: {message}"),
        }
    }
}

impl std::error::Error for CarrierError {}

#[cfg(feature = "acc-carrier")]
mod acc_carrier {
    use super::CarrierError;
    use crate::scene::Color;
    use crate::spec::{Data, DataDelta, Spec};
    use crate::state::ReaderState;

    fn encode<T: acc::Encode>(value: &T) -> Result<Vec<u8>, CarrierError> {
        acc::encode_frame(value).map_err(|error| CarrierError::Encode(error.to_string()))
    }

    fn decode<T: acc::Decode>(bytes: &[u8]) -> Result<T, CarrierError> {
        acc::decode_frame(bytes).map_err(|error| CarrierError::Decode(error.to_string()))
    }

    pub fn encode_spec(spec: &Spec) -> Result<Vec<u8>, CarrierError> {
        encode(spec)
    }

    pub fn decode_spec(bytes: &[u8]) -> Result<Spec, CarrierError> {
        decode(bytes)
    }

    pub fn encode_data(data: &Data) -> Result<Vec<u8>, CarrierError> {
        encode(data)
    }

    pub fn decode_data(bytes: &[u8]) -> Result<Data, CarrierError> {
        decode(bytes)
    }

    pub fn encode_delta(delta: &DataDelta) -> Result<Vec<u8>, CarrierError> {
        encode(delta)
    }

    pub fn decode_delta(bytes: &[u8]) -> Result<DataDelta, CarrierError> {
        decode(bytes)
    }

    pub fn encode_state(state: &ReaderState) -> Result<Vec<u8>, CarrierError> {
        encode(state)
    }

    pub fn decode_state(bytes: &[u8]) -> Result<ReaderState, CarrierError> {
        decode(bytes)
    }

    pub fn encode_color(color: &Color) -> Result<Vec<u8>, CarrierError> {
        encode(color)
    }

    pub fn decode_color(bytes: &[u8]) -> Result<Color, CarrierError> {
        decode(bytes)
    }
}

#[cfg(feature = "acc-carrier")]
pub use acc_carrier::{
    decode_color, decode_data, decode_delta, decode_spec, decode_state, encode_color, encode_data,
    encode_delta, encode_spec, encode_state,
};

#[cfg(feature = "json")]
mod json_carrier {
    use super::CarrierError;
    use crate::data::Datum;
    use crate::link::LinkSlot;
    use crate::scene::{Color, Margin, Style};
    use crate::spec::{Data, DataDelta, Spec};
    use crate::state::ReaderState;
    use serde::Deserialize;

    fn to_json<T: serde::Serialize>(value: &T) -> Result<String, CarrierError> {
        serde_json::to_string(value).map_err(|error| CarrierError::Encode(error.to_string()))
    }

    fn from_json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, CarrierError> {
        serde_json::from_str(text).map_err(|error| CarrierError::Decode(error.to_string()))
    }

    fn datum_to_json(datum: &Datum) -> Result<serde_json::Value, CarrierError> {
        match datum {
            Datum::Null => Ok(serde_json::Value::Null),
            Datum::Bool(flag) => Ok(serde_json::Value::Bool(*flag)),
            Datum::Number(number) => {
                let number = serde_json::Number::from_f64(*number).ok_or_else(|| {
                    CarrierError::Encode("link slot number is not finite".to_string())
                })?;
                Ok(serde_json::Value::Number(number))
            }
            Datum::Str(text) => Ok(serde_json::Value::String(text.clone())),
        }
    }

    fn datum_from_json(value: &serde_json::Value) -> Result<Datum, CarrierError> {
        match value {
            serde_json::Value::Null => Ok(Datum::Null),
            serde_json::Value::Bool(flag) => Ok(Datum::Bool(*flag)),
            serde_json::Value::Number(number) => number
                .as_f64()
                .map(Datum::Number)
                .ok_or_else(|| CarrierError::Decode("link slot number is not finite".to_string())),
            serde_json::Value::String(text) => Ok(Datum::Str(text.clone())),
            _ => Err(CarrierError::Decode(
                "link slot values must be scalars".to_string(),
            )),
        }
    }

    pub fn spec_to_json(spec: &Spec) -> Result<String, CarrierError> {
        to_json(spec)
    }

    pub fn spec_from_json(text: &str) -> Result<Spec, CarrierError> {
        from_json(text)
    }

    pub fn data_to_json(data: &Data) -> Result<String, CarrierError> {
        to_json(data)
    }

    pub fn data_from_json(text: &str) -> Result<Data, CarrierError> {
        from_json(text)
    }

    pub fn delta_to_json(delta: &DataDelta) -> Result<String, CarrierError> {
        to_json(delta)
    }

    pub fn delta_from_json(text: &str) -> Result<DataDelta, CarrierError> {
        from_json(text)
    }

    pub fn state_to_json(state: &ReaderState) -> Result<String, CarrierError> {
        to_json(state)
    }

    pub fn state_from_json(text: &str) -> Result<ReaderState, CarrierError> {
        from_json(text)
    }

    pub fn color_to_json(color: &Color) -> Result<String, CarrierError> {
        to_json(color)
    }

    pub fn color_from_json(text: &str) -> Result<Color, CarrierError> {
        from_json(text)
    }

    pub fn style_to_json(style: &Style) -> Result<String, CarrierError> {
        to_json(style)
    }

    pub fn style_from_json(text: &str) -> Result<Style, CarrierError> {
        from_json(text)
    }

    pub fn margin_to_json(margin: &Margin) -> Result<String, CarrierError> {
        to_json(margin)
    }

    pub fn margin_from_json(text: &str) -> Result<Margin, CarrierError> {
        from_json(text)
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct SlotText {
        fields: Vec<String>,
        tuples: Vec<Vec<serde_json::Value>>,
    }

    /// Encode a linkage slot as the strict JSON object `{ "fields": [...], "tuples": [[...]] }`.
    pub fn link_slot_to_json(slot: &LinkSlot) -> Result<String, CarrierError> {
        slot.validate()
            .map_err(|error| CarrierError::Encode(error.to_string()))?;
        let mut tuples = Vec::with_capacity(slot.tuples.len());
        for tuple in &slot.tuples {
            let mut encoded = Vec::with_capacity(tuple.len());
            for datum in tuple {
                encoded.push(datum_to_json(datum)?);
            }
            tuples.push(encoded);
        }
        let value = serde_json::json!({
            "fields": slot.fields,
            "tuples": tuples,
        });
        to_json(&value)
    }

    /// Decode the JSON object produced by [`link_slot_to_json`] and validate the slot shape.
    pub fn link_slot_from_json(text: &str) -> Result<LinkSlot, CarrierError> {
        let parsed: SlotText = from_json(text)?;
        let mut tuples = Vec::with_capacity(parsed.tuples.len());
        for tuple in &parsed.tuples {
            let mut decoded = Vec::with_capacity(tuple.len());
            for value in tuple {
                decoded.push(datum_from_json(value)?);
            }
            tuples.push(decoded);
        }
        let slot = LinkSlot {
            fields: parsed.fields,
            tuples,
        };
        slot.validate()
            .map_err(|error| CarrierError::Decode(error.to_string()))?;
        Ok(slot)
    }
}

#[cfg(feature = "json")]
pub use json_carrier::{
    color_from_json, color_to_json, data_from_json, data_to_json, delta_from_json, delta_to_json,
    link_slot_from_json, link_slot_to_json, margin_from_json, margin_to_json, spec_from_json,
    spec_to_json, state_from_json, state_to_json, style_from_json, style_to_json,
};
