//! Columnar JSON form of [`Data`] and [`DataDelta`] (ADR 0112).
//!
//! Serialization writes `{ "ids": [...], "columns": { "field": [values...] } }` and, only when
//! some cells are missing rather than explicitly null, `"missing": { "field": [row indices] }`.
//! Field names appear once per column and row values stay parallel to `ids`. The decoder also
//! accepts the legacy row-shaped `{ "rows": [{ "id": ..., "fields": {...} }] }` form so existing
//! payloads can migrate without a flag day. `DataDelta` uses the same columnar object for its
//! `append` and `update` row sets; `remove` stays a row-id list.

use crate::spec::{Data, DataDelta, Row, Value};
use serde::de::{self, MapAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde::{Deserialize, Deserializer};
use std::fmt;

fn column_names(rows: &[Row]) -> Result<Vec<String>, String> {
    let mut names: Vec<String> = Vec::new();
    for row in rows {
        let Value::Map(pairs) = &row.fields else {
            return Err(format!("row {:?} fields must be a map", row.id));
        };
        for (key, _) in pairs {
            if !names.iter().any(|name| name == key) {
                names.push(key.clone());
            }
        }
    }
    Ok(names)
}

struct ColumnsSer<'a>(Vec<(String, Vec<Option<&'a Value>>)>);

impl Serialize for ColumnsSer<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, values) in &self.0 {
            map.serialize_entry(name, values)?;
        }
        map.end()
    }
}

struct MissingSer<'a>(&'a [(String, Vec<usize>)]);

impl Serialize for MissingSer<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, indices) in self.0 {
            map.serialize_entry(name, indices)?;
        }
        map.end()
    }
}

fn serialize_rows<S: Serializer>(rows: &[Row], serializer: S) -> Result<S::Ok, S::Error> {
    let names = column_names(rows).map_err(serde::ser::Error::custom)?;
    let mut columns = Vec::with_capacity(names.len());
    let mut missing: Vec<(String, Vec<usize>)> = Vec::new();
    for name in names {
        let mut values = Vec::with_capacity(rows.len());
        let mut absent = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            let Value::Map(pairs) = &row.fields else {
                return Err(serde::ser::Error::custom(format!(
                    "row {:?} fields must be a map",
                    row.id
                )));
            };
            match pairs.iter().find(|(key, _)| key == &name) {
                Some((_, value)) => values.push(Some(value)),
                None => {
                    values.push(None);
                    absent.push(index);
                }
            }
        }
        if !absent.is_empty() {
            missing.push((name.clone(), absent));
        }
        columns.push((name, values));
    }
    let mut map = serializer.serialize_map(Some(if missing.is_empty() { 2 } else { 3 }))?;
    let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
    map.serialize_entry("ids", &ids)?;
    map.serialize_entry("columns", &ColumnsSer(columns))?;
    if !missing.is_empty() {
        map.serialize_entry("missing", &MissingSer(&missing))?;
    }
    map.end()
}

impl Serialize for Data {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serialize_rows(&self.rows, serializer)
    }
}

struct Columns(Vec<(String, Vec<Value>)>);

impl<'de> Deserialize<'de> for Columns {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ColumnsVisitor;

        impl<'de> Visitor<'de> for ColumnsVisitor {
            type Value = Columns;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object mapping field names to value arrays")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut columns: Vec<(String, Vec<Value>)> = Vec::new();
                let mut seen: Vec<String> = Vec::new();
                while let Some(name) = map.next_key::<String>()? {
                    if seen.iter().any(|existing| existing == &name) {
                        return Err(de::Error::duplicate_field("column"));
                    }
                    seen.push(name.clone());
                    let values = map.next_value::<Vec<Value>>()?;
                    columns.push((name, values));
                }
                Ok(Columns(columns))
            }
        }

        deserializer.deserialize_map(ColumnsVisitor)
    }
}

struct MissingColumns(Vec<(String, Vec<usize>)>);

impl<'de> Deserialize<'de> for MissingColumns {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MissingVisitor;

        impl<'de> Visitor<'de> for MissingVisitor {
            type Value = MissingColumns;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object mapping field names to row index arrays")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut missing: Vec<(String, Vec<usize>)> = Vec::new();
                let mut seen: Vec<String> = Vec::new();
                while let Some(name) = map.next_key::<String>()? {
                    if seen.iter().any(|existing| existing == &name) {
                        return Err(de::Error::duplicate_field("missing column"));
                    }
                    seen.push(name.clone());
                    missing.push((name, map.next_value()?));
                }
                Ok(MissingColumns(missing))
            }
        }

        deserializer.deserialize_map(MissingVisitor)
    }
}

fn build_columnar(
    ids: Vec<String>,
    columns: Vec<(String, Vec<Value>)>,
    missing: Vec<(String, Vec<usize>)>,
) -> Result<Data, String> {
    let count = ids.len();
    for (name, values) in &columns {
        if values.len() != count {
            return Err(format!(
                "column {name:?} has {} values, expected {count}",
                values.len()
            ));
        }
    }
    for (name, indices) in &missing {
        if !columns.iter().any(|(column, _)| column == name) {
            return Err(format!("missing refers to unknown column {name:?}"));
        }
        let mut seen = Vec::with_capacity(indices.len());
        for &index in indices {
            if index >= count {
                return Err(format!(
                    "missing index {index} for column {name:?} is out of range"
                ));
            }
            if seen.contains(&index) {
                return Err(format!(
                    "missing index {index} for column {name:?} repeats"
                ));
            }
            seen.push(index);
        }
    }
    let mut rows = Vec::with_capacity(count);
    for (index, id) in ids.into_iter().enumerate() {
        let fields = columns
            .iter()
            .filter(|(name, _)| {
                !missing
                    .iter()
                    .any(|(missing_name, indices)| missing_name == name && indices.contains(&index))
            })
            .map(|(name, values)| (name.clone(), values[index].clone()))
            .collect();
        rows.push(Row {
            id,
            fields: Value::Map(fields),
        });
    }
    Ok(Data { rows })
}

struct DataVisitor;

impl<'de> Visitor<'de> for DataVisitor {
    type Value = Data;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("data as { ids, columns [, missing] } or legacy { rows }")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut ids: Option<Vec<String>> = None;
        let mut columns: Option<Columns> = None;
        let mut missing: Option<MissingColumns> = None;
        let mut rows: Option<Vec<Row>> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "ids" => {
                    if ids.is_some() {
                        return Err(de::Error::duplicate_field("ids"));
                    }
                    ids = Some(map.next_value()?);
                }
                "columns" => {
                    if columns.is_some() {
                        return Err(de::Error::duplicate_field("columns"));
                    }
                    columns = Some(map.next_value()?);
                }
                "missing" => {
                    if missing.is_some() {
                        return Err(de::Error::duplicate_field("missing"));
                    }
                    missing = Some(map.next_value()?);
                }
                "rows" => {
                    if rows.is_some() {
                        return Err(de::Error::duplicate_field("rows"));
                    }
                    rows = Some(map.next_value()?);
                }
                other => {
                    return Err(de::Error::unknown_field(
                        other,
                        &["ids", "columns", "missing", "rows"],
                    ));
                }
            }
        }
        match (ids, columns, missing, rows) {
            (None, None, None, Some(rows)) => Ok(Data { rows }),
            (Some(ids), Some(Columns(columns)), missing, None) => {
                let missing = missing
                    .map(|MissingColumns(entries)| entries)
                    .unwrap_or_default();
                build_columnar(ids, columns, missing).map_err(de::Error::custom)
            }
            _ => Err(de::Error::custom(
                "data must be either columnar { ids, columns [, missing] } or legacy { rows }",
            )),
        }
    }
}

impl<'de> Deserialize<'de> for Data {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(DataVisitor)
    }
}

struct DeltaRows(Vec<Row>);

impl<'de> Deserialize<'de> for DeltaRows {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Input {
            Columnar(Data),
            Legacy(Vec<Row>),
        }
        Ok(match Input::deserialize(deserializer)? {
            Input::Columnar(data) => DeltaRows(data.rows),
            Input::Legacy(rows) => DeltaRows(rows),
        })
    }
}

struct ColumnarDeltaRows<'a>(&'a [Row]);

impl Serialize for ColumnarDeltaRows<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serialize_rows(self.0, serializer)
    }
}

impl Serialize for DataDelta {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let fields = usize::from(!self.append.is_empty())
            + usize::from(!self.update.is_empty())
            + usize::from(!self.remove.is_empty());
        let mut map = serializer.serialize_map(Some(fields))?;
        if !self.append.is_empty() {
            map.serialize_entry("append", &ColumnarDeltaRows(&self.append))?;
        }
        if !self.update.is_empty() {
            map.serialize_entry("update", &ColumnarDeltaRows(&self.update))?;
        }
        if !self.remove.is_empty() {
            map.serialize_entry("remove", &self.remove)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for DataDelta {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DeltaVisitor;

        impl<'de> Visitor<'de> for DeltaVisitor {
            type Value = DataDelta;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a delta with append, update and/or remove")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut append: Option<DeltaRows> = None;
                let mut update: Option<DeltaRows> = None;
                let mut remove: Option<Vec<String>> = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "append" => {
                            if append.is_some() {
                                return Err(de::Error::duplicate_field("append"));
                            }
                            append = Some(map.next_value()?);
                        }
                        "update" => {
                            if update.is_some() {
                                return Err(de::Error::duplicate_field("update"));
                            }
                            update = Some(map.next_value()?);
                        }
                        "remove" => {
                            if remove.is_some() {
                                return Err(de::Error::duplicate_field("remove"));
                            }
                            remove = Some(map.next_value()?);
                        }
                        other => {
                            return Err(de::Error::unknown_field(
                                other,
                                &["append", "update", "remove"],
                            ));
                        }
                    }
                }
                Ok(DataDelta {
                    append: append.map(|rows| rows.0).unwrap_or_default(),
                    update: update.map(|rows| rows.0).unwrap_or_default(),
                    remove: remove.unwrap_or_default(),
                })
            }
        }

        deserializer.deserialize_map(DeltaVisitor)
    }
}

#[cfg(feature = "schema")]
impl schemars::JsonSchema for Data {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Data".into()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        concat!(module_path!(), "::Data").into()
    }

    fn json_schema(_gen: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "object",
            "properties": {
                "ids": {
                    "type": "array",
                    "items": { "type": "string" }
                },
                "columns": {
                    "type": "object",
                    "additionalProperties": {
                        "type": "array",
                        "items": {}
                    }
                },
                "missing": {
                    "type": "object",
                    "additionalProperties": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 0 }
                    }
                }
            },
            "required": ["ids", "columns"],
            "additionalProperties": false
        })
    }
}
