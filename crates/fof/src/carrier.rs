//! Serialization carriers (ADR 0012): framed acc binary bytes and JSON text.
//!
//! The core is typed Rust values. Both carriers are optional features:
//! `acc-carrier` encodes the closed grammar and reader state as framed acc bytes
//! (`acc::encode_frame` with the `AccWire` declared layer; `Data` is a schema-bearing
//! `TypedRecords` batch, ADR 0112), `json` encodes the same values as compact JSON text
//! (`Data` is columnar: `ids` + `columns`).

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

    fn strip_generic<'a>(ty: &'a str, name: &str) -> Option<&'a str> {
        let rest = ty.strip_prefix(name)?.trim_start();
        let rest = rest.strip_prefix('<')?.strip_suffix('>')?;
        Some(rest.trim())
    }

    fn split_top_level(ty: &str) -> Vec<&str> {
        let mut parts = Vec::new();
        let mut depth = 0usize;
        let mut start = 0usize;
        for (index, ch) in ty.char_indices() {
            match ch {
                '<' | '(' | '[' => depth += 1,
                '>' | ')' | ']' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    parts.push(ty[start..index].trim());
                    start = index + 1;
                }
                _ => {}
            }
        }
        if start <= ty.len() {
            parts.push(ty[start..].trim());
        }
        parts
    }

    fn convert_ty(
        ty: &str,
        child: Option<fn() -> &'static acc::TypeDesc>,
        depth: usize,
    ) -> acc::Spec {
        if depth > 64 {
            return acc::Spec::Variant;
        }
        let ty = ty.trim();
        if let Some(inner) = strip_generic(ty, "Option") {
            return convert_ty(inner, child, depth + 1);
        }
        if let Some(inner) = strip_generic(ty, "Box") {
            return convert_ty(inner, child, depth + 1);
        }
        if let Some(inner) = strip_generic(ty, "Vec") {
            return acc::Spec::List(Box::new(convert_ty(inner, child, depth + 1)));
        }
        if let Some(inner) = strip_generic(ty, "BTreeMap").or_else(|| strip_generic(ty, "HashMap"))
        {
            let parts = split_top_level(inner);
            if parts.len() == 2 && matches!(parts[0], "String" | "str") {
                return acc::Spec::Map(Box::new(convert_ty(parts[1], child, depth + 1)));
            }
            return acc::Spec::Variant;
        }
        if ty.starts_with('[') && ty.ends_with(']') {
            let inner = &ty[1..ty.len() - 1];
            if let Some((element, _length)) = inner.rsplit_once(';') {
                return acc::Spec::List(Box::new(convert_ty(element, child, depth + 1)));
            }
        }
        if ty.starts_with('(') || ty.starts_with('&') {
            return acc::Spec::Variant;
        }
        match ty {
            "String" | "str" => acc::Spec::Str,
            "bool" => acc::Spec::Bool,
            "u8" => acc::Spec::U8,
            "u16" => acc::Spec::U16,
            "u32" => acc::Spec::U32,
            "u64" | "usize" => acc::Spec::U64,
            "i8" => acc::Spec::I8,
            "i16" => acc::Spec::I16,
            "i32" => acc::Spec::I32,
            "i64" | "isize" => acc::Spec::I64,
            "f32" => acc::Spec::F32,
            "f64" => acc::Spec::F64,
            "Value" | "Number" => acc::Spec::Variant,
            _ => match child {
                Some(child) => convert_desc(child(), depth + 1),
                None => acc::Spec::Variant,
            },
        }
    }

    fn convert_desc(desc: &acc::TypeDesc, depth: usize) -> acc::Spec {
        if desc.is_enum || desc.fields.is_empty() {
            return acc::Spec::Variant;
        }
        let mut fields = Vec::with_capacity(desc.fields.len());
        for field in desc.fields {
            fields.push(acc::Field {
                name: field.name.to_string(),
                ty: convert_ty(field.ty, field.child, depth + 1),
                optional: field.optional,
            });
        }
        if fields.len() > 64 {
            return acc::Spec::Variant;
        }
        acc::Spec::structure(fields)
    }

    /// Bridge a descriptor (`acc::TypeDesc`) to `acc::typed::Spec` for use with acc's direct
    /// JSON text converters (not the FoF acc binary wire). Enums, tuples and open value fields
    /// map to `variant` because `acc::typed::Spec` has no enum/tuple schema kinds; recursive
    /// types are cut at depth 64.
    pub fn acc_json_spec_from_descriptor(desc: &acc::TypeDesc) -> acc::Spec {
        convert_desc(desc, 0)
    }

    /// `acc::typed::Spec` describing FoF's columnar JSON text form of `Spec` (derived from the
    /// `AccWire` descriptor; the acc binary data wire is a dynamic `TypedRecords` batch instead).
    pub fn acc_json_spec() -> acc::Spec {
        acc_json_spec_from_descriptor(<Spec as acc::Schema>::desc())
    }

    /// `acc::typed::Spec` describing FoF's JSON text form of `ReaderState`.
    pub fn acc_json_state_spec() -> acc::Spec {
        acc_json_spec_from_descriptor(<ReaderState as acc::Schema>::desc())
    }
}

#[cfg(feature = "acc-carrier")]
pub use acc_carrier::{
    acc_json_spec, acc_json_spec_from_descriptor, acc_json_state_spec, decode_color, decode_data,
    decode_delta, decode_spec, decode_state, encode_color, encode_data, encode_delta, encode_spec,
    encode_state,
};

#[cfg(feature = "json")]
mod json_carrier {
    use super::CarrierError;
    use crate::data::Datum;
    use crate::link::LinkSlot;
    use crate::scene::{Color, Margin, Scene, Style};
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

    pub fn scene_to_json(scene: &Scene) -> Result<String, CarrierError> {
        to_json(scene)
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
    link_slot_from_json, link_slot_to_json, margin_from_json, margin_to_json, scene_to_json,
    spec_from_json, spec_to_json, state_from_json, state_to_json, style_from_json, style_to_json,
};
