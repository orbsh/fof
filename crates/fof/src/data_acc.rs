//! acc wire codec for [`Data`] (ADR 0112): a `TypedRecords` batch whose schema header carries
//! the columns once.
//!
//! The schema is always:
//!
//! ```text
//! struct { id: str, fields: struct { <column>: <type>, ... } }
//! ```
//!
//! Rows are positional struct documents; field names and column type tags do not repeat in the
//! rows. Uniform scalar columns use their typed schema (`bool`, `i64`, `u64`, `f64`, `str`);
//! columns mixing kinds or containing explicit null use `variant`. Missing values mark the field
//! optional (absent in the row document, absent again after decoding); explicit null stays
//! present through the variant layer.

use crate::spec::{Data, Row, Value};
use acc::{Decode, Encode, Field, Schema, Spec as AccSpec, TypeDesc, TypedRecords};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Bool,
    Int,
    Uint,
    Float,
    Str,
}

impl Kind {
    fn of(value: &Value) -> Result<Option<Self>, acc::Error> {
        Ok(match value {
            Value::Null => None,
            Value::Bool(_) => Some(Self::Bool),
            Value::Int(_) => Some(Self::Int),
            Value::Uint(_) => Some(Self::Uint),
            Value::Float(_) => Some(Self::Float),
            Value::Str(_) => Some(Self::Str),
            Value::Bytes(_) | Value::List(_) | Value::Map(_) => {
                return Err(acc::Error::Value(
                    "data row field must be a scalar value".to_string(),
                ));
            }
        })
    }

    fn schema(self) -> AccSpec {
        match self {
            Self::Bool => AccSpec::Bool,
            Self::Int => AccSpec::I64,
            Self::Uint => AccSpec::U64,
            Self::Float => AccSpec::F64,
            Self::Str => AccSpec::Str,
        }
    }
}

struct Column {
    name: String,
    kind: Option<Kind>,
    missing: bool,
    mixed: bool,
    has_null: bool,
}

impl Column {
    fn schema(&self) -> AccSpec {
        if self.has_null || self.mixed {
            AccSpec::Variant
        } else {
            self.kind.map_or(AccSpec::Variant, Kind::schema)
        }
    }
}

fn map_pairs<'a>(value: &'a Value, what: &str) -> Result<&'a [(String, Value)], acc::Error> {
    match value {
        Value::Map(pairs) => Ok(pairs),
        _ => Err(acc::Error::Value(format!("{what} must be a map"))),
    }
}

fn data_schema(data: &Data) -> Result<AccSpec, acc::Error> {
    let mut columns: Vec<Column> = Vec::new();
    for row in &data.rows {
        for (key, _) in map_pairs(&row.fields, "row fields")? {
            if !columns.iter().any(|column| column.name == *key) {
                columns.push(Column {
                    name: key.clone(),
                    kind: None,
                    missing: false,
                    mixed: false,
                    has_null: false,
                });
            }
        }
    }
    for row in &data.rows {
        let pairs = map_pairs(&row.fields, "row fields")?;
        let mut present = vec![false; columns.len()];
        for (key, value) in pairs {
            let index = columns
                .iter()
                .position(|column| column.name == *key)
                .ok_or_else(|| acc::Error::Value("unknown row field".to_string()))?;
            present[index] = true;
            let column = &mut columns[index];
            match Kind::of(value)? {
                Some(kind) => match column.kind {
                    None => column.kind = Some(kind),
                    Some(previous) if previous != kind => column.mixed = true,
                    Some(_) => {}
                },
                None => column.has_null = true,
            }
        }
        for (index, column) in columns.iter_mut().enumerate() {
            if !present[index] {
                column.missing = true;
            }
        }
    }
    let field_schema = AccSpec::Struct {
        fields: columns
            .iter()
            .map(|column| Field {
                name: column.name.clone(),
                ty: column.schema(),
                optional: column.missing,
            })
            .collect(),
        open: false,
    };
    Ok(AccSpec::Struct {
        fields: vec![
            Field {
                name: "id".to_string(),
                ty: AccSpec::Str,
                optional: false,
            },
            Field {
                name: "fields".to_string(),
                ty: field_schema,
                optional: false,
            },
        ],
        open: false,
    })
}

impl Encode for Data {
    fn encode(&self, w: &mut acc::Writer) -> Result<(), acc::Error> {
        let schema = data_schema(self)?;
        let mut rows = Vec::with_capacity(self.rows.len());
        for row in &self.rows {
            let pairs = map_pairs(&row.fields, "row fields")?;
            rows.push(Value::Map(vec![
                ("id".to_string(), Value::Str(row.id.clone())),
                ("fields".to_string(), Value::Map(pairs.to_vec())),
            ]));
        }
        let records = TypedRecords { schema, rows };
        records.encode(w)
    }
}

fn value_field<'a>(pairs: &'a [(String, Value)], name: &str) -> Result<&'a Value, acc::Error> {
    pairs
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
        .ok_or_else(|| acc::Error::Value(format!("typed data row lacks {name:?}")))
}

impl Decode for Data {
    fn decode(r: &mut acc::Reader<'_>) -> Result<Self, acc::Error> {
        let records = TypedRecords::decode(r)?;
        let AccSpec::Struct { fields: top, open } = &records.schema else {
            return Err(acc::Error::Value(
                "typed data schema must be a struct".to_string(),
            ));
        };
        if *open || top.len() != 2 {
            return Err(acc::Error::Value(
                "typed data schema must be struct { id, fields }".to_string(),
            ));
        }
        let id_field = top
            .iter()
            .find(|field| field.name == "id")
            .ok_or_else(|| acc::Error::Value("typed data schema lacks id".to_string()))?;
        if id_field.ty != AccSpec::Str || id_field.optional {
            return Err(acc::Error::Value(
                "typed data schema id must be a required str".to_string(),
            ));
        }
        let fields_field = top
            .iter()
            .find(|field| field.name == "fields")
            .ok_or_else(|| acc::Error::Value("typed data schema lacks fields".to_string()))?;
        match &fields_field.ty {
            AccSpec::Struct { open: false, .. } if !fields_field.optional => {}
            _ => {
                return Err(acc::Error::Value(
                    "typed data schema fields must be a required struct".to_string(),
                ));
            }
        }
        let mut rows = Vec::with_capacity(records.rows.len());
        for row in records.rows {
            let pairs = map_pairs(&row, "typed data row")?;
            let id = match value_field(pairs, "id")? {
                Value::Str(id) => id.clone(),
                _ => {
                    return Err(acc::Error::Value(
                        "typed data row id must be a string".to_string(),
                    ));
                }
            };
            let fields = match value_field(pairs, "fields")? {
                Value::Map(fields) => Value::Map(fields.clone()),
                _ => {
                    return Err(acc::Error::Value(
                        "typed data row fields must be a map".to_string(),
                    ));
                }
            };
            rows.push(Row { id, fields });
        }
        Ok(Data { rows })
    }
}

/// Static descriptor for the columnar JSON form of `Data` used by the closed-grammar bridge
/// (`acc_typed_spec`). The actual acc data wire is a dynamic `TypedRecords` batch (ADR 0112).
impl Schema for Data {
    fn desc() -> &'static TypeDesc {
        static FIELDS: &[acc::FieldDesc] = &[
            acc::FieldDesc {
                name: "ids",
                ty: "Vec<String>",
                optional: false,
                child: None,
            },
            acc::FieldDesc {
                name: "columns",
                ty: "BTreeMap<String, Vec<Value>>",
                optional: false,
                child: None,
            },
        ];
        static DESC: TypeDesc = TypeDesc {
            name: "Data",
            is_enum: false,
            fields: FIELDS,
            variants: &[],
        };
        &DESC
    }
}
