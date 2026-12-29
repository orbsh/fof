//! Columnar JSON form of [`Data`] (ADR 0112).
//!
//! Serialization writes `{ "ids": [...], "columns": { "field": [values...] } }`: field names
//! appear once per column and row values stay parallel to `ids`. The decoder also accepts the
//! legacy row-shaped `{ "rows": [{ "id": ..., "fields": {...} }] }` form so existing payloads
//! can migrate without a flag day. Missing cells and explicit nulls both serialize as JSON null.

use crate::spec::{Data, Row, Value};
use serde::de::{self, MapAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, SerializeStruct, Serializer};
use serde::{Deserialize, Deserializer};
use std::fmt;

fn column_names(data: &Data) -> Result<Vec<String>, String> {
    let mut names: Vec<String> = Vec::new();
    for row in &data.rows {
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

impl Serialize for Data {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let names = column_names(self).map_err(serde::ser::Error::custom)?;
        let mut columns = Vec::with_capacity(names.len());
        for name in names {
            let mut values = Vec::with_capacity(self.rows.len());
            for row in &self.rows {
                let Value::Map(pairs) = &row.fields else {
                    return Err(serde::ser::Error::custom(format!(
                        "row {:?} fields must be a map",
                        row.id
                    )));
                };
                values.push(
                    pairs
                        .iter()
                        .find(|(key, _)| key == &name)
                        .map(|(_, value)| value),
                );
            }
            columns.push((name, values));
        }
        let mut state = serializer.serialize_struct("Data", 2)?;
        let ids: Vec<&str> = self.rows.iter().map(|row| row.id.as_str()).collect();
        state.serialize_field("ids", &ids)?;
        state.serialize_field("columns", &ColumnsSer(columns))?;
        state.end()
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

struct DataVisitor;

impl<'de> Visitor<'de> for DataVisitor {
    type Value = Data;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("data as { ids, columns } or legacy { rows }")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut ids: Option<Vec<String>> = None;
        let mut columns: Option<Columns> = None;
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
                "rows" => {
                    if rows.is_some() {
                        return Err(de::Error::duplicate_field("rows"));
                    }
                    rows = Some(map.next_value()?);
                }
                other => {
                    return Err(de::Error::unknown_field(other, &["ids", "columns", "rows"]));
                }
            }
        }
        match (ids, columns, rows) {
            (None, None, Some(rows)) => Ok(Data { rows }),
            (Some(ids), Some(Columns(columns)), None) => {
                let count = ids.len();
                for (name, values) in &columns {
                    if values.len() != count {
                        return Err(de::Error::custom(format!(
                            "column {name:?} has {} values, expected {count}",
                            values.len()
                        )));
                    }
                }
                let mut rows = Vec::with_capacity(count);
                for (index, id) in ids.into_iter().enumerate() {
                    let fields = columns
                        .iter()
                        .map(|(name, values)| (name.clone(), values[index].clone()))
                        .collect();
                    rows.push(Row {
                        id,
                        fields: Value::Map(fields),
                    });
                }
                Ok(Data { rows })
            }
            _ => Err(de::Error::custom(
                "data must be either columnar { ids, columns } or legacy { rows }",
            )),
        }
    }
}

impl<'de> Deserialize<'de> for Data {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(DataVisitor)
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
                }
            },
            "required": ["ids", "columns"],
            "additionalProperties": false
        })
    }
}
