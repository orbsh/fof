//! Evaluated data rows and the transform pipeline (ADR 0008).
//!
//! M1 validation settles that every referenced field is present and non-null; execution walks the
//! rows in input order, applies `filter`, `sort` and `aggregate`, and leaves the layout-class
//! transforms (`dodge`) to the scene builder — stacking is layout state there too, and smoothing
//! is evaluated here as a per-series moving average.

use crate::scene::SceneError;
use crate::spec::{
    AggregateKind, CompareOp, Data, DataDelta, Predicate, Row, SortOrder, Spec, Transform,
};
use crate::validate::{Code, Diagnostic, Path, ValidationErrors};
use acc::Value;
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// One scalar field value. Numbers are `f64` (chart geometry); strings and booleans keep their
/// type so category identity and ordering do not collapse `1` and `"1"`.
#[derive(Debug, Clone, PartialEq)]
pub enum Datum {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
}

impl serde::Serialize for Datum {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Datum::Null => serializer.serialize_unit(),
            Datum::Bool(flag) => serializer.serialize_bool(*flag),
            Datum::Number(number) => serializer.serialize_f64(*number),
            Datum::Str(text) => serializer.serialize_str(text),
        }
    }
}

impl<'de> serde::Deserialize<'de> for Datum {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct DatumVisitor;
        impl serde::de::Visitor<'_> for DatumVisitor {
            type Value = Datum;
            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a null, boolean, number or string scalar")
            }
            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(Datum::Null)
            }
            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(Datum::Null)
            }
            fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
                Ok(Datum::Bool(value))
            }
            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
                Ok(Datum::Number(value as f64))
            }
            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
                Ok(Datum::Number(value as f64))
            }
            fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E> {
                Ok(Datum::Number(value))
            }
            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
                Ok(Datum::Str(value.to_string()))
            }
            fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
                Ok(Datum::Str(value))
            }
        }
        deserializer.deserialize_any(DatumVisitor)
    }
}

impl Datum {
    /// Convert an `acc::Value` scalar to a datum. Non-scalars (bytes, lists, maps) become `Null`;
    /// validation has already refused them where they matter.
    pub fn from_value(value: &Value) -> Self {
        match value {
            Value::Null => Datum::Null,
            Value::Bool(b) => Datum::Bool(*b),
            Value::Int(i) => Datum::Number(*i as f64),
            Value::Uint(u) => Datum::Number(*u as f64),
            Value::Float(f) => Datum::Number(*f),
            Value::Str(s) => Datum::Str(s.clone()),
            Value::Bytes(_) | Value::List(_) | Value::Map(_) => Datum::Null,
        }
    }

    /// The number, when the datum is numeric.
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Datum::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// The display label used for tick labels, series names and event values.
    pub fn label(&self) -> String {
        match self {
            Datum::Null => "null".to_string(),
            Datum::Bool(b) => b.to_string(),
            Datum::Number(n) => format_number(*n),
            Datum::Str(s) => s.clone(),
        }
    }

    /// A total order across the scalar kinds: null < bool < number < str.
    pub fn cmp_total(&self, other: &Self) -> Ordering {
        fn rank(datum: &Datum) -> u8 {
            match datum {
                Datum::Null => 0,
                Datum::Bool(_) => 1,
                Datum::Number(_) => 2,
                Datum::Str(_) => 3,
            }
        }
        rank(self)
            .cmp(&rank(other))
            .then_with(|| match (self, other) {
                (Datum::Null, Datum::Null) => Ordering::Equal,
                (Datum::Bool(a), Datum::Bool(b)) => a.cmp(b),
                (Datum::Number(a), Datum::Number(b)) => a.total_cmp(b),
                (Datum::Str(a), Datum::Str(b)) => a.cmp(b),
                _ => Ordering::Equal,
            })
    }
}

/// Format a number without a trailing `.0` for integral values.
pub(crate) fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
}

/// One row after row-field conversion.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DataRow {
    pub id: String,
    pub fields: BTreeMap<String, Datum>,
}

impl DataRow {
    pub(crate) fn get(&self, field: &str) -> Option<&Datum> {
        self.fields.get(field)
    }
}

/// The evaluated table plus the readout counters the scene reports.
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluated {
    pub rows: Vec<DataRow>,
    pub rows_in: usize,
}

fn render_error(path: Path, message: impl Into<String>) -> SceneError {
    SceneError::Render {
        path,
        message: message.into(),
    }
}

fn rows_from_spec(spec: &Spec) -> Vec<DataRow> {
    rows_from_data(&spec.data)
}

pub(crate) fn rows_from_data(data: &Data) -> Vec<DataRow> {
    data.rows
        .iter()
        .map(|row| {
            let mut fields = BTreeMap::new();
            if let Value::Map(pairs) = &row.fields {
                for (key, value) in pairs {
                    fields.insert(key.clone(), Datum::from_value(value));
                }
            }
            DataRow {
                id: row.id.clone(),
                fields,
            }
        })
        .collect()
}

pub(crate) fn eval_predicate(predicate: &Predicate, row: &DataRow) -> bool {
    match predicate {
        Predicate::Compare { field, cmp, value } => {
            let Some(left) = row.get(field) else {
                return false;
            };
            let right = Datum::from_value(value);
            let ord = left.cmp_total(&right);
            match cmp {
                CompareOp::Eq => ord == Ordering::Equal,
                CompareOp::Ne => ord != Ordering::Equal,
                CompareOp::Lt => ord == Ordering::Less,
                CompareOp::Le => ord != Ordering::Greater,
                CompareOp::Gt => ord == Ordering::Greater,
                CompareOp::Ge => ord != Ordering::Less,
            }
        }
        Predicate::And { clauses } => clauses.iter().all(|clause| eval_predicate(clause, row)),
        Predicate::Or { clauses } => clauses.iter().any(|clause| eval_predicate(clause, row)),
        Predicate::Not { clause } => !eval_predicate(clause, row),
        Predicate::IsNull { field } => matches!(row.get(field), None | Some(Datum::Null)),
        Predicate::NotNull { field } => !matches!(row.get(field), None | Some(Datum::Null)),
        Predicate::In { field, values } => row.get(field).is_some_and(|left| {
            values
                .iter()
                .any(|value| left.cmp_total(&Datum::from_value(value)) == Ordering::Equal)
        }),
        Predicate::Like {
            field,
            pattern,
            ignore_case,
        } => match row.get(field) {
            Some(Datum::Str(text)) => {
                if *ignore_case {
                    wildcard_match(&pattern.to_lowercase(), &text.to_lowercase())
                } else {
                    wildcard_match(pattern, text)
                }
            }
            _ => false,
        },
        Predicate::Between { field, low, high } => row
            .get(field)
            .and_then(Datum::as_number)
            .is_some_and(|number| number >= *low && number <= *high),
    }
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut p, mut t) = (0, 0);
    let (mut star, mut retry) = (None, 0);
    while t < text.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            retry = t;
            p += 1;
        } else if let Some(start) = star {
            p = start + 1;
            retry += 1;
            t = retry;
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

type Partitions = Vec<(Vec<String>, Vec<usize>)>;

fn partition_by_fields(
    rows: &[DataRow],
    fields: &[String],
    base: &Path,
) -> Result<Partitions, SceneError> {
    let mut groups: Partitions = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let mut key = Vec::with_capacity(fields.len());
        for (field_index, field) in fields.iter().enumerate() {
            let datum = datum_for(
                row,
                field,
                &base.clone().field("group_by").index(field_index),
            )?;
            key.push(datum.label());
        }
        if let Some((_, indices)) = groups.iter_mut().find(|(existing, _)| existing == &key) {
            indices.push(index);
        } else {
            groups.push((key, vec![index]));
        }
    }
    Ok(groups)
}

fn partition_indices(
    spec: &Spec,
    rows: &[DataRow],
    base: &Path,
    group_by: &[String],
) -> Result<Partitions, SceneError> {
    let mut groups: Partitions = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let mut key: Vec<String> = Vec::new();
        if let Some(series) = spec.series.as_ref() {
            let datum = datum_for(row, &series.field, &base.clone().field("series"))?;
            key.push(datum.label());
        }
        for (group_index, group_field) in group_by.iter().enumerate() {
            let datum = datum_for(
                row,
                group_field,
                &base.clone().field("group_by").index(group_index),
            )?;
            key.push(datum.label());
        }
        if let Some((_, indices)) = groups.iter_mut().find(|(existing, _)| existing == &key) {
            indices.push(index);
        } else {
            groups.push((key, vec![index]));
        }
    }
    Ok(groups)
}

fn datum_for<'a>(row: &'a DataRow, field: &str, path: &Path) -> Result<&'a Datum, SceneError> {
    row.get(field)
        .ok_or_else(|| render_error(path.clone(), format!("field {field:?} is missing")))
}

fn median_sorted(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let middle = values.len() / 2;
    if values.len() % 2 == 1 {
        values[middle]
    } else {
        (values[middle - 1] + values[middle]) / 2.0
    }
}

fn quantile_sorted(values: &[f64], q: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    if values.len() == 1 {
        return values[0];
    }
    let q = q.clamp(0.0, 1.0);
    let position = q * (values.len() - 1) as f64;
    let lower = position.floor() as usize;
    let upper = (lower + 1).min(values.len() - 1);
    let fraction = position - lower as f64;
    values[lower] + (values[upper] - values[lower]) * fraction
}

fn variance_values(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    values
        .iter()
        .map(|value| {
            let delta = value - mean;
            delta * delta
        })
        .sum::<f64>()
        / values.len() as f64
}

fn aggregate_rows(
    rows: &[DataRow],
    group_by: &[String],
    ops: &[crate::spec::AggregateOp],
    base: &Path,
) -> Result<Vec<DataRow>, SceneError> {
    let mut groups: Vec<(Vec<Datum>, Vec<&DataRow>)> = Vec::new();
    for row in rows {
        let mut key = Vec::with_capacity(group_by.len());
        for field in group_by {
            key.push(datum_for(row, field, &base.clone().field("group_by"))?.clone());
        }
        if let Some((_, members)) = groups.iter_mut().find(|(existing, _)| *existing == key) {
            members.push(row);
        } else {
            groups.push((key, vec![row]));
        }
    }

    let mut out = Vec::with_capacity(groups.len());
    for (index, (key, members)) in groups.iter().enumerate() {
        let mut fields = BTreeMap::new();
        for (field, datum) in group_by.iter().zip(key.iter()) {
            fields.insert(field.clone(), datum.clone());
        }
        for (op_index, op) in ops.iter().enumerate() {
            let op_path = base.clone().field("ops").index(op_index);
            let value = match op.op {
                AggregateKind::Count => Datum::Number(members.len() as f64),
                AggregateKind::Sum => {
                    let field = op.field.as_deref().unwrap_or("");
                    let mut sum = 0.0;
                    for row in members {
                        sum += datum_for(row, field, &op_path.clone().field("field"))?
                            .as_number()
                            .unwrap_or(0.0);
                    }
                    Datum::Number(sum)
                }
                AggregateKind::Mean => {
                    let field = op.field.as_deref().unwrap_or("");
                    let mut sum = 0.0;
                    for row in members {
                        sum += datum_for(row, field, &op_path.clone().field("field"))?
                            .as_number()
                            .unwrap_or(0.0);
                    }
                    Datum::Number(if members.is_empty() {
                        0.0
                    } else {
                        sum / members.len() as f64
                    })
                }
                AggregateKind::Median => {
                    let field = op.field.as_deref().unwrap_or("");
                    let mut values: Vec<f64> = Vec::with_capacity(members.len());
                    for row in members {
                        values.push(
                            datum_for(row, field, &op_path.clone().field("field"))?
                                .as_number()
                                .unwrap_or(0.0),
                        );
                    }
                    values.sort_by(|left, right| left.total_cmp(right));
                    Datum::Number(median_sorted(&values))
                }
                AggregateKind::Quantile => {
                    let field = op.field.as_deref().unwrap_or("");
                    let mut values: Vec<f64> = Vec::with_capacity(members.len());
                    for row in members {
                        values.push(
                            datum_for(row, field, &op_path.clone().field("field"))?
                                .as_number()
                                .unwrap_or(0.0),
                        );
                    }
                    values.sort_by(|left, right| left.total_cmp(right));
                    Datum::Number(quantile_sorted(&values, op.q.unwrap_or(0.5)))
                }
                AggregateKind::CountDistinct => {
                    let field = op.field.as_deref().unwrap_or("");
                    let mut seen: std::collections::BTreeSet<String> =
                        std::collections::BTreeSet::new();
                    for row in members {
                        let datum = datum_for(row, field, &op_path.clone().field("field"))?;
                        seen.insert(datum.label());
                    }
                    Datum::Number(seen.len() as f64)
                }
                AggregateKind::Mode => {
                    let field = op.field.as_deref().unwrap_or("");
                    let mut best: Option<(String, usize, Datum)> = None;
                    for row in members {
                        let datum = datum_for(row, field, &op_path.clone().field("field"))?;
                        let label = datum.label();
                        let count = members
                            .iter()
                            .filter_map(|member| {
                                datum_for(member, field, &op_path.clone().field("field")).ok()
                            })
                            .filter(|candidate| candidate.label() == label)
                            .count();
                        if best
                            .as_ref()
                            .is_none_or(|(_, best_count, _)| count > *best_count)
                        {
                            best = Some((label, count, datum.clone()));
                        }
                    }
                    best.map(|(_, _, datum)| datum).unwrap_or(Datum::Null)
                }
                AggregateKind::First | AggregateKind::Last => {
                    let field = op.field.as_deref().unwrap_or("");
                    let member = if matches!(op.op, AggregateKind::First) {
                        members.first()
                    } else {
                        members.last()
                    };
                    match member {
                        Some(row) => {
                            datum_for(row, field, &op_path.clone().field("field"))?.clone()
                        }
                        None => Datum::Null,
                    }
                }
                AggregateKind::Variance | AggregateKind::StdDev => {
                    let field = op.field.as_deref().unwrap_or("");
                    let mut values: Vec<f64> = Vec::with_capacity(members.len());
                    for row in members {
                        values.push(
                            datum_for(row, field, &op_path.clone().field("field"))?
                                .as_number()
                                .unwrap_or(0.0),
                        );
                    }
                    let variance = variance_values(&values);
                    Datum::Number(if matches!(op.op, AggregateKind::StdDev) {
                        variance.sqrt()
                    } else {
                        variance
                    })
                }
                AggregateKind::Product => {
                    let field = op.field.as_deref().unwrap_or("");
                    let mut product = 1.0;
                    for row in members {
                        product *= datum_for(row, field, &op_path.clone().field("field"))?
                            .as_number()
                            .unwrap_or(0.0);
                    }
                    Datum::Number(product)
                }
                AggregateKind::Range => {
                    let field = op.field.as_deref().unwrap_or("");
                    let mut min = f64::INFINITY;
                    let mut max = f64::NEG_INFINITY;
                    let mut count = 0usize;
                    for row in members {
                        let value = datum_for(row, field, &op_path.clone().field("field"))?
                            .as_number()
                            .unwrap_or(0.0);
                        if value < min {
                            min = value;
                        }
                        if value > max {
                            max = value;
                        }
                        count += 1;
                    }
                    Datum::Number(if count == 0 { 0.0 } else { max - min })
                }
                AggregateKind::Min | AggregateKind::Max => {
                    let field = op.field.as_deref().unwrap_or("");
                    let mut best: Option<Datum> = None;
                    for row in members {
                        let datum = datum_for(row, field, &op_path.clone().field("field"))?.clone();
                        best = Some(match best {
                            None => datum,
                            Some(current) => {
                                let take = if matches!(op.op, AggregateKind::Min) {
                                    datum.cmp_total(&current) == Ordering::Less
                                } else {
                                    datum.cmp_total(&current) == Ordering::Greater
                                };
                                if take { datum } else { current }
                            }
                        });
                    }
                    best.unwrap_or(Datum::Null)
                }
            };
            fields.insert(op.output.clone(), value);
        }
        let id = if group_by.is_empty() {
            "all".to_string()
        } else {
            key.iter()
                .map(Datum::label)
                .collect::<Vec<_>>()
                .join("\u{1f}")
        };
        // An aggregate over no rows produces no groups; `index` is unused for identity.
        let _ = index;
        out.push(DataRow { id, fields });
    }
    Ok(out)
}

/// Evaluate the transform pipeline over the inline rows.
pub(crate) fn evaluate(spec: &Spec) -> Result<Evaluated, SceneError> {
    let mut rows = rows_from_spec(spec);
    let rows_in = rows.len();

    for (index, transform) in spec.transforms.iter().enumerate() {
        let base = Path::new().field("transforms").index(index);
        match transform {
            Transform::Filter { predicate } => {
                rows.retain(|row| eval_predicate(predicate, row));
            }
            Transform::Sort { keys } => {
                rows.sort_by(|a, b| {
                    for key in keys {
                        let left = a.get(&key.field).unwrap_or(&Datum::Null);
                        let right = b.get(&key.field).unwrap_or(&Datum::Null);
                        let ord = left.cmp_total(right);
                        let ord = match key.order {
                            SortOrder::Asc => ord,
                            SortOrder::Desc => ord.reverse(),
                        };
                        if ord != Ordering::Equal {
                            return ord;
                        }
                    }
                    Ordering::Equal
                });
            }
            Transform::Aggregate { group_by, ops } => {
                rows = aggregate_rows(&rows, group_by, ops, &base)?;
            }
            Transform::Stack { .. } => {
                // Stacking is a layout state applied by the scene builder (ADR 0009).
            }
            Transform::Dodge { .. } => {
                // Dodging is a layout state applied by the scene builder.
            }
            Transform::Bin {
                field,
                step,
                output,
            } => {
                if !step.is_finite() || *step <= 0.0 {
                    return Err(render_error(
                        base.clone().field("step"),
                        "bin step must be a finite positive number",
                    ));
                }
                for row in &mut rows {
                    let value = match row.get(field) {
                        Some(Datum::Number(value)) => *value,
                        _ => {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("bin requires numeric values in field {field:?}"),
                            ));
                        }
                    };
                    let lower = (value / step).floor() * step;
                    if !lower.is_finite() {
                        return Err(render_error(
                            base.clone().field("field"),
                            format!("bin result is not finite for field {field:?}"),
                        ));
                    }
                    let lower = if lower == 0.0 { 0.0 } else { lower };
                    row.fields.insert(output.clone(), Datum::Number(lower));
                }
            }
            Transform::Fold { fields, key, value } => {
                if fields.is_empty() {
                    return Err(render_error(
                        base.clone().field("fields"),
                        "fold needs at least one field",
                    ));
                }
                let mut out = Vec::with_capacity(rows.len() * fields.len());
                for row in rows {
                    let mut surviving = row.fields.clone();
                    for field in fields {
                        surviving.remove(field);
                    }
                    for field in fields {
                        let datum = row.fields.get(field).cloned().ok_or_else(|| {
                            render_error(
                                base.clone().field("fields"),
                                format!("fold field {field:?} is missing"),
                            )
                        })?;
                        let mut fields_map = surviving.clone();
                        fields_map.insert(key.clone(), Datum::Str(field.clone()));
                        fields_map.insert(value.clone(), datum);
                        out.push(DataRow {
                            id: format!("{}:{}", row.id, field),
                            fields: fields_map,
                        });
                    }
                }
                rows = out;
            }
            Transform::Window {
                field,
                size,
                op,
                q,
                output,
                align,
                group_by,
            } => {
                if !size.is_finite() || *size < 1.0 || size.fract() != 0.0 {
                    return Err(render_error(
                        base.clone().field("size"),
                        "window size must be a positive integer",
                    ));
                }
                let groups = partition_indices(spec, &rows, &base, group_by)?;
                let mut updates: Vec<(usize, f64)> = Vec::new();
                for (_, indices) in &groups {
                    let size = *size as usize;
                    for (position, &row_index) in indices.iter().enumerate() {
                        let (start, end) = match align.unwrap_or(crate::spec::WindowAlign::Trailing)
                        {
                            crate::spec::WindowAlign::Trailing => {
                                (position.saturating_sub(size - 1), position)
                            }
                            crate::spec::WindowAlign::Leading => {
                                (position, (position + size - 1).min(indices.len() - 1))
                            }
                            crate::spec::WindowAlign::Centered => {
                                let back = (size - 1) / 2;
                                let forward = size - 1 - back;
                                (
                                    position.saturating_sub(back),
                                    (position + forward).min(indices.len() - 1),
                                )
                            }
                        };
                        let window = &indices[start..=end];
                        if matches!(op, AggregateKind::CountDistinct) {
                            let mut seen: std::collections::BTreeSet<String> =
                                std::collections::BTreeSet::new();
                            for &member in window {
                                let datum = rows[member].get(field).ok_or_else(|| {
                                    render_error(
                                        base.clone().field("field"),
                                        format!("window field {field:?} is missing"),
                                    )
                                })?;
                                seen.insert(datum.label());
                            }
                            updates.push((row_index, seen.len() as f64));
                            continue;
                        }
                        let mut sum = 0.0;
                        let mut product = 1.0;
                        let mut count = 0usize;
                        let mut values: Vec<f64> = Vec::with_capacity(window.len());
                        let mut min = f64::INFINITY;
                        let mut max = f64::NEG_INFINITY;
                        for &member in window {
                            let value = match rows[member].get(field) {
                                Some(Datum::Number(value)) => *value,
                                _ => {
                                    return Err(render_error(
                                        base.clone().field("field"),
                                        format!(
                                            "window requires numeric values in field {field:?}"
                                        ),
                                    ));
                                }
                            };
                            sum += value;
                            product *= value;
                            count += 1;
                            values.push(value);
                            if value < min {
                                min = value;
                            }
                            if value > max {
                                max = value;
                            }
                        }
                        let result = match op {
                            AggregateKind::Count => count as f64,
                            AggregateKind::Sum => sum,
                            AggregateKind::Mean => {
                                if count == 0 {
                                    0.0
                                } else {
                                    sum / count as f64
                                }
                            }
                            AggregateKind::Median => {
                                values.sort_by(|left, right| left.total_cmp(right));
                                median_sorted(&values)
                            }
                            AggregateKind::Quantile => {
                                values.sort_by(|left, right| left.total_cmp(right));
                                quantile_sorted(&values, q.unwrap_or(0.5))
                            }
                            AggregateKind::First => values.first().copied().unwrap_or(0.0),
                            AggregateKind::Last => values.last().copied().unwrap_or(0.0),
                            AggregateKind::Variance | AggregateKind::StdDev => {
                                let variance = variance_values(&values);
                                if matches!(op, AggregateKind::StdDev) {
                                    variance.sqrt()
                                } else {
                                    variance
                                }
                            }
                            AggregateKind::CountDistinct => 0.0,
                            AggregateKind::Mode => {
                                let mut best: Option<(usize, f64)> = None;
                                for value in &values {
                                    let count =
                                        values.iter().filter(|other| *other == value).count();
                                    if best.is_none_or(|(best_count, _)| count > best_count) {
                                        best = Some((count, *value));
                                    }
                                }
                                best.map(|(_, value)| value).unwrap_or(0.0)
                            }
                            AggregateKind::Min => min,
                            AggregateKind::Max => max,
                            AggregateKind::Range => {
                                if count == 0 {
                                    0.0
                                } else {
                                    max - min
                                }
                            }
                            AggregateKind::Product => {
                                if count == 0 {
                                    1.0
                                } else {
                                    product
                                }
                            }
                        };
                        if !result.is_finite() {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("window result is not finite for field {field:?}"),
                            ));
                        }
                        updates.push((row_index, result));
                    }
                }
                for (row_index, result) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(result));
                }
            }
            Transform::Cumsum {
                field,
                output,
                group_by,
            } => {
                let groups = partition_indices(spec, &rows, &base, group_by)?;
                let mut updates: Vec<(usize, f64)> = Vec::new();
                for (_, indices) in &groups {
                    let mut sum = 0.0;
                    for &row_index in indices {
                        let value = match rows[row_index].get(field) {
                            Some(Datum::Number(value)) => *value,
                            _ => {
                                return Err(render_error(
                                    base.clone().field("field"),
                                    format!("cumsum requires numeric values in field {field:?}"),
                                ));
                            }
                        };
                        sum += value;
                        if !sum.is_finite() {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("cumsum result is not finite for field {field:?}"),
                            ));
                        }
                        updates.push((row_index, sum));
                    }
                }
                for (row_index, result) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(result));
                }
            }
            Transform::Cumprod {
                field,
                output,
                group_by,
            } => {
                let groups = partition_indices(spec, &rows, &base, group_by)?;
                let mut updates: Vec<(usize, f64)> = Vec::new();
                for (_, indices) in &groups {
                    let mut product = 1.0;
                    for &row_index in indices {
                        let value = match rows[row_index].get(field) {
                            Some(Datum::Number(value)) => *value,
                            _ => {
                                return Err(render_error(
                                    base.clone().field("field"),
                                    format!("cumprod requires numeric values in field {field:?}"),
                                ));
                            }
                        };
                        product *= value;
                        if !product.is_finite() {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("cumprod result is not finite for field {field:?}"),
                            ));
                        }
                        updates.push((row_index, product));
                    }
                }
                for (row_index, result) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(result));
                }
            }
            Transform::Cummax {
                field,
                output,
                group_by,
            }
            | Transform::Cummin {
                field,
                output,
                group_by,
            } => {
                let name = if matches!(transform, Transform::Cummax { .. }) {
                    "cummax"
                } else {
                    "cummin"
                };
                let is_max = matches!(transform, Transform::Cummax { .. });
                let groups = partition_indices(spec, &rows, &base, group_by)?;
                let mut updates: Vec<(usize, f64)> = Vec::new();
                for (_, indices) in &groups {
                    let mut best: Option<f64> = None;
                    for &row_index in indices {
                        let value = match rows[row_index].get(field) {
                            Some(Datum::Number(value)) => *value,
                            _ => {
                                return Err(render_error(
                                    base.clone().field("field"),
                                    format!("{name} requires numeric values in field {field:?}"),
                                ));
                            }
                        };
                        let next = match best {
                            None => value,
                            Some(current) => {
                                if is_max {
                                    current.max(value)
                                } else {
                                    current.min(value)
                                }
                            }
                        };
                        if !next.is_finite() {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("{name} result is not finite for field {field:?}"),
                            ));
                        }
                        best = Some(next);
                        updates.push((row_index, next));
                    }
                }
                for (row_index, result) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(result));
                }
            }
            Transform::Round {
                field,
                digits,
                output,
            } => {
                if *digits > 12 {
                    return Err(render_error(
                        base.clone().field("digits"),
                        "round digits must be at most 12",
                    ));
                }
                let scale = 10_f64.powi(*digits as i32);
                let mut updates: Vec<f64> = Vec::with_capacity(rows.len());
                for row in &rows {
                    let value = match row.get(field) {
                        Some(Datum::Number(value)) if value.is_finite() => *value,
                        _ => {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("round requires numeric values in field {field:?}"),
                            ));
                        }
                    };
                    let scaled = value * scale;
                    let rounded = if scaled.is_finite() {
                        scaled.round() / scale
                    } else {
                        value
                    };
                    if !rounded.is_finite() {
                        return Err(render_error(
                            base.clone().field("field"),
                            format!("round result is not finite for field {field:?}"),
                        ));
                    }
                    updates.push(rounded);
                }
                for (row, value) in rows.iter_mut().zip(updates) {
                    row.fields.insert(output.clone(), Datum::Number(value));
                }
            }
            Transform::ZScore {
                field,
                group_by,
                output,
            } => {
                let groups = partition_by_fields(&rows, group_by, &base)?;
                let mut updates: Vec<(usize, f64)> = Vec::new();
                for (_, indices) in &groups {
                    let mut values: Vec<f64> = Vec::with_capacity(indices.len());
                    for &row_index in indices {
                        let value = match rows[row_index].get(field) {
                            Some(Datum::Number(value)) if value.is_finite() => *value,
                            _ => {
                                return Err(render_error(
                                    base.clone().field("field"),
                                    format!("zscore requires numeric values in field {field:?}"),
                                ));
                            }
                        };
                        values.push(value);
                    }
                    let mean = values.iter().sum::<f64>() / values.len() as f64;
                    let variance = values
                        .iter()
                        .map(|value| {
                            let delta = value - mean;
                            delta * delta
                        })
                        .sum::<f64>()
                        / values.len() as f64;
                    if !mean.is_finite() || !variance.is_finite() {
                        return Err(render_error(
                            base.clone().field("field"),
                            format!("zscore statistics are not finite for field {field:?}"),
                        ));
                    }
                    let deviation = variance.sqrt();
                    for (&row_index, &value) in indices.iter().zip(values.iter()) {
                        let z = if deviation == 0.0 {
                            0.0
                        } else {
                            (value - mean) / deviation
                        };
                        if !z.is_finite() {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("zscore result is not finite for field {field:?}"),
                            ));
                        }
                        updates.push((row_index, z));
                    }
                }
                updates.sort_by_key(|(row_index, _)| *row_index);
                for (row_index, value) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(value));
                }
            }
            Transform::Percent {
                field,
                group_by,
                output,
            } => {
                let groups = partition_by_fields(&rows, group_by, &base)?;
                let mut updates: Vec<(usize, f64)> = Vec::new();
                for (_, indices) in &groups {
                    let mut values: Vec<f64> = Vec::with_capacity(indices.len());
                    for &row_index in indices {
                        let value = match rows[row_index].get(field) {
                            Some(Datum::Number(value)) if value.is_finite() => *value,
                            _ => {
                                return Err(render_error(
                                    base.clone().field("field"),
                                    format!("percent requires numeric values in field {field:?}"),
                                ));
                            }
                        };
                        values.push(value);
                    }
                    let sum = values.iter().sum::<f64>();
                    if !sum.is_finite() {
                        return Err(render_error(
                            base.clone().field("field"),
                            format!("percent group sum is not finite for field {field:?}"),
                        ));
                    }
                    for (&row_index, &value) in indices.iter().zip(values.iter()) {
                        let percent = if sum == 0.0 { 0.0 } else { value / sum * 100.0 };
                        if !percent.is_finite() {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("percent result is not finite for field {field:?}"),
                            ));
                        }
                        updates.push((row_index, percent));
                    }
                }
                updates.sort_by_key(|(row_index, _)| *row_index);
                for (row_index, value) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(value));
                }
            }
            Transform::Ewma {
                field,
                alpha,
                output,
                group_by,
            } => {
                if !alpha.is_finite() || *alpha <= 0.0 || *alpha > 1.0 {
                    return Err(render_error(
                        base.clone().field("alpha"),
                        "ewma alpha must be finite and in (0, 1]",
                    ));
                }
                let groups = partition_indices(spec, &rows, &base, group_by)?;
                let mut updates: Vec<(usize, f64)> = Vec::new();
                for (_, indices) in &groups {
                    let mut running: Option<f64> = None;
                    for &row_index in indices {
                        let value = match rows[row_index].get(field) {
                            Some(Datum::Number(value)) if value.is_finite() => *value,
                            _ => {
                                return Err(render_error(
                                    base.clone().field("field"),
                                    format!("ewma requires numeric values in field {field:?}"),
                                ));
                            }
                        };
                        let next = match running {
                            None => value,
                            Some(previous) => *alpha * value + (1.0 - *alpha) * previous,
                        };
                        if !next.is_finite() {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("ewma result is not finite for field {field:?}"),
                            ));
                        }
                        running = Some(next);
                        updates.push((row_index, next));
                    }
                }
                updates.sort_by_key(|(row_index, _)| *row_index);
                for (row_index, value) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(value));
                }
            }
            Transform::Normalize {
                field,
                group_by,
                output,
            } => {
                let groups = partition_by_fields(&rows, group_by, &base)?;
                let mut updates: Vec<(usize, f64)> = Vec::new();
                for (_, indices) in &groups {
                    let mut sum = 0.0;
                    for &row_index in indices {
                        let value = match rows[row_index].get(field) {
                            Some(Datum::Number(value)) => *value,
                            _ => {
                                return Err(render_error(
                                    base.clone().field("field"),
                                    format!("normalize requires numeric values in field {field:?}"),
                                ));
                            }
                        };
                        sum += value;
                        if !sum.is_finite() {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("normalize sum is not finite for field {field:?}"),
                            ));
                        }
                    }
                    for &row_index in indices {
                        let value = match rows[row_index].get(field) {
                            Some(Datum::Number(value)) => *value,
                            _ => {
                                return Err(render_error(
                                    base.clone().field("field"),
                                    format!("normalize requires numeric values in field {field:?}"),
                                ));
                            }
                        };
                        let result = if sum == 0.0 { 0.0 } else { value / sum };
                        if !result.is_finite() {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("normalize result is not finite for field {field:?}"),
                            ));
                        }
                        updates.push((row_index, result));
                    }
                }
                for (row_index, result) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(result));
                }
            }
            Transform::Diff {
                field,
                output,
                group_by,
            } => {
                let groups = partition_indices(spec, &rows, &base, group_by)?;
                let mut updates: Vec<(usize, f64)> = Vec::new();
                for (_, indices) in &groups {
                    let mut previous: Option<f64> = None;
                    for &row_index in indices {
                        let value = match rows[row_index].get(field) {
                            Some(Datum::Number(value)) => *value,
                            _ => {
                                return Err(render_error(
                                    base.clone().field("field"),
                                    format!("diff requires numeric values in field {field:?}"),
                                ));
                            }
                        };
                        let result = match previous {
                            Some(previous) => value - previous,
                            None => 0.0,
                        };
                        if !result.is_finite() {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("diff result is not finite for field {field:?}"),
                            ));
                        }
                        updates.push((row_index, result));
                        previous = Some(value);
                    }
                }
                for (row_index, result) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(result));
                }
            }
            Transform::Clamp {
                field,
                min,
                max,
                output,
            } => {
                if min.is_none() && max.is_none() {
                    return Err(render_error(
                        base.clone().field("min"),
                        "clamp requires min or max",
                    ));
                }
                if let (Some(lo), Some(hi)) = (min, max)
                    && lo > hi
                {
                    return Err(render_error(
                        base.clone().field("min"),
                        "clamp min must not exceed max",
                    ));
                }
                let mut updates: Vec<(usize, f64)> = Vec::with_capacity(rows.len());
                for (row_index, row) in rows.iter().enumerate() {
                    let value = match row.get(field) {
                        Some(Datum::Number(value)) => *value,
                        _ => {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("clamp requires numeric values in field {field:?}"),
                            ));
                        }
                    };
                    let mut result = value;
                    if let Some(lo) = min
                        && result < *lo
                    {
                        result = *lo;
                    }
                    if let Some(hi) = max
                        && result > *hi
                    {
                        result = *hi;
                    }
                    if !result.is_finite() {
                        return Err(render_error(
                            base.clone().field("field"),
                            format!("clamp result is not finite for field {field:?}"),
                        ));
                    }
                    updates.push((row_index, result));
                }
                for (row_index, result) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(result));
                }
            }
            Transform::Rank {
                field,
                order,
                group_by,
                output,
            } => {
                let groups = partition_by_fields(&rows, group_by, &base)?;
                let mut updates: Vec<(usize, f64)> = Vec::new();
                for (_, indices) in &groups {
                    let mut values: Vec<(usize, f64)> = Vec::with_capacity(indices.len());
                    for &row_index in indices {
                        let value = match rows[row_index].get(field) {
                            Some(Datum::Number(value)) => *value,
                            _ => {
                                return Err(render_error(
                                    base.clone().field("field"),
                                    format!("rank requires numeric values in field {field:?}"),
                                ));
                            }
                        };
                        values.push((row_index, value));
                    }
                    values.sort_by(|left, right| {
                        let ord = left.1.total_cmp(&right.1);
                        let ord = match order {
                            SortOrder::Asc => ord,
                            SortOrder::Desc => ord.reverse(),
                        };
                        ord.then(left.0.cmp(&right.0))
                    });
                    for (rank, (row_index, _)) in values.iter().enumerate() {
                        updates.push((*row_index, (rank + 1) as f64));
                    }
                }
                for (row_index, result) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(result));
                }
            }
            Transform::Lag {
                field,
                offset,
                output,
                group_by,
            } => {
                if !offset.is_finite() || *offset < 1.0 || offset.fract() != 0.0 {
                    return Err(render_error(
                        base.clone().field("offset"),
                        "lag offset must be a positive integer",
                    ));
                }
                let offset = *offset as usize;
                let groups = partition_indices(spec, &rows, &base, group_by)?;
                let mut updates: Vec<(usize, f64)> = Vec::new();
                for (_, indices) in &groups {
                    let mut values: Vec<f64> = Vec::with_capacity(indices.len());
                    for &row_index in indices {
                        let value = match rows[row_index].get(field) {
                            Some(Datum::Number(value)) => *value,
                            _ => {
                                return Err(render_error(
                                    base.clone().field("field"),
                                    format!("lag requires numeric values in field {field:?}"),
                                ));
                            }
                        };
                        values.push(value);
                    }
                    for (position, &row_index) in indices.iter().enumerate() {
                        let result = if position >= offset {
                            values[position - offset]
                        } else {
                            0.0
                        };
                        updates.push((row_index, result));
                    }
                }
                for (row_index, result) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(result));
                }
            }
            Transform::Rename { from, to } => {
                if to.is_empty() {
                    return Err(render_error(
                        base.clone().field("to"),
                        "rename target is empty",
                    ));
                }
                if from != to && rows.iter().any(|row| row.get(to).is_some()) {
                    return Err(render_error(
                        base.clone().field("to"),
                        format!("rename target {to:?} collides with an existing field"),
                    ));
                }
                for row in &mut rows {
                    if from == to {
                        if row.get(from).is_none() {
                            return Err(render_error(
                                base.clone().field("from"),
                                format!("rename source field {from:?} is missing"),
                            ));
                        }
                        continue;
                    }
                    let datum = row.fields.remove(from).ok_or_else(|| {
                        render_error(
                            base.clone().field("from"),
                            format!("rename source field {from:?} is missing"),
                        )
                    })?;
                    row.fields.insert(to.clone(), datum);
                }
            }
            Transform::Select { fields } => {
                if fields.is_empty() {
                    return Err(render_error(
                        base.clone().field("fields"),
                        "select fields are empty",
                    ));
                }
                let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
                for field in fields {
                    if !seen.insert(field.as_str()) {
                        return Err(render_error(
                            base.clone().field("fields"),
                            format!("duplicate selected field {field:?}"),
                        ));
                    }
                }
                for row in &mut rows {
                    let mut kept = std::collections::BTreeMap::new();
                    for field in fields {
                        let datum = row.get(field).cloned().ok_or_else(|| {
                            render_error(
                                base.clone().field("fields"),
                                format!("selected field {field:?} is missing"),
                            )
                        })?;
                        kept.insert(field.clone(), datum);
                    }
                    row.fields = kept;
                }
            }
            Transform::Drop { fields } => {
                if fields.is_empty() {
                    return Err(render_error(
                        base.clone().field("fields"),
                        "drop fields are empty",
                    ));
                }
                let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
                for field in fields {
                    if !seen.insert(field.as_str()) {
                        return Err(render_error(
                            base.clone().field("fields"),
                            format!("duplicate dropped field {field:?}"),
                        ));
                    }
                }
                for row in &mut rows {
                    for field in fields {
                        if row.fields.remove(field).is_none() {
                            return Err(render_error(
                                base.clone().field("fields"),
                                format!("dropped field {field:?} is missing"),
                            ));
                        }
                    }
                }
            }
            Transform::Dedupe { fields } => {
                if fields.is_empty() {
                    return Err(render_error(
                        base.clone().field("fields"),
                        "dedupe fields are empty",
                    ));
                }
                let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
                for field in fields {
                    if !seen.insert(field.as_str()) {
                        return Err(render_error(
                            base.clone().field("fields"),
                            format!("duplicate dedupe field {field:?}"),
                        ));
                    }
                }
                let mut seen_keys: std::collections::BTreeSet<Vec<String>> =
                    std::collections::BTreeSet::new();
                let mut kept = Vec::with_capacity(rows.len());
                for row in rows.drain(..) {
                    let mut key = Vec::with_capacity(fields.len());
                    for field in fields {
                        let datum = row.get(field).ok_or_else(|| {
                            render_error(
                                base.clone().field("fields"),
                                format!("dedupe field {field:?} is missing"),
                            )
                        })?;
                        key.push(datum.label());
                    }
                    if seen_keys.insert(key.clone()) {
                        kept.push(row);
                    }
                }
                rows = kept;
            }
            Transform::Fill {
                field,
                value,
                output,
            } => {
                if !value.is_finite() {
                    return Err(render_error(
                        base.clone().field("value"),
                        "fill value must be finite",
                    ));
                }
                let mut updates: Vec<(usize, f64)> = Vec::with_capacity(rows.len());
                for (row_index, row) in rows.iter().enumerate() {
                    let result = match row.get(field) {
                        Some(Datum::Number(value)) if value.is_finite() => *value,
                        Some(Datum::Null) | None => *value,
                        Some(Datum::Number(_)) => {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("fill requires finite numeric values in field {field:?}"),
                            ));
                        }
                        _ => {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("fill requires numeric values in field {field:?}"),
                            ));
                        }
                    };
                    updates.push((row_index, result));
                }
                for (row_index, result) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(result));
                }
            }
            Transform::Exp { field, output } => {
                let mut updates: Vec<(usize, f64)> = Vec::with_capacity(rows.len());
                for (row_index, row) in rows.iter().enumerate() {
                    let value = match row.get(field) {
                        Some(Datum::Number(value)) if value.is_finite() => *value,
                        _ => {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("exp requires numeric values in field {field:?}"),
                            ));
                        }
                    };
                    let result = value.exp();
                    if !result.is_finite() {
                        return Err(render_error(
                            base.clone().field("field"),
                            format!("exp result is not finite for field {field:?}"),
                        ));
                    }
                    updates.push((row_index, result));
                }
                for (row_index, result) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(result));
                }
            }
            Transform::Log { field, output } => {
                let mut updates: Vec<(usize, f64)> = Vec::with_capacity(rows.len());
                for (row_index, row) in rows.iter().enumerate() {
                    let value = match row.get(field) {
                        Some(Datum::Number(value)) if value.is_finite() && *value > 0.0 => *value,
                        _ => {
                            return Err(render_error(
                                base.clone().field("field"),
                                format!("log requires positive numeric values in field {field:?}"),
                            ));
                        }
                    };
                    let result = value.ln();
                    if !result.is_finite() {
                        return Err(render_error(
                            base.clone().field("field"),
                            format!("log result is not finite for field {field:?}"),
                        ));
                    }
                    updates.push((row_index, result));
                }
                for (row_index, result) in updates {
                    rows[row_index]
                        .fields
                        .insert(output.clone(), Datum::Number(result));
                }
            }
            Transform::DropNull { fields } => {
                if fields.is_empty() {
                    return Err(render_error(
                        base.clone().field("fields"),
                        "drop_null fields are empty",
                    ));
                }
                let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
                for field in fields {
                    if !seen.insert(field.as_str()) {
                        return Err(render_error(
                            base.clone().field("fields"),
                            format!("duplicate drop_null field {field:?}"),
                        ));
                    }
                }
                rows.retain(|row| {
                    fields.iter().all(|field| {
                        matches!(row.get(field), Some(datum) if !matches!(datum, Datum::Null))
                    })
                });
            }
            Transform::Reverse => {
                rows.reverse();
            }
            Transform::Sample { stride } => {
                if *stride == 0 {
                    return Err(render_error(
                        base.clone().field("stride"),
                        "sample stride must be at least 1",
                    ));
                }
                rows = rows
                    .into_iter()
                    .enumerate()
                    .filter(|(index, _)| index % stride == 0)
                    .map(|(_, row)| row)
                    .collect();
            }
            Transform::Limit { count, offset } => {
                if *count == 0 {
                    return Err(render_error(
                        base.clone().field("count"),
                        "limit count must be at least 1",
                    ));
                }
                let start = offset.unwrap_or(0).min(rows.len());
                rows = rows
                    .into_iter()
                    .skip(start)
                    .take(*count)
                    .collect::<Vec<_>>();
            }
            Transform::TopN {
                field,
                count,
                order,
                group_by,
            } => {
                if *count == 0 {
                    return Err(render_error(
                        base.clone().field("count"),
                        "top_n count must be at least 1",
                    ));
                }
                let direction = order.unwrap_or(SortOrder::Desc);
                let groups = partition_indices(spec, &rows, &base, group_by)?;
                let mut selected = vec![false; rows.len()];
                for (_, indices) in &groups {
                    let mut ranked = indices.clone();
                    ranked.sort_by(|&left_index, &right_index| {
                        let left = rows[left_index].get(field).unwrap_or(&Datum::Null);
                        let right = rows[right_index].get(field).unwrap_or(&Datum::Null);
                        let ord = match direction {
                            SortOrder::Asc => left.cmp_total(right),
                            SortOrder::Desc => left.cmp_total(right).reverse(),
                        };
                        ord.then_with(|| left_index.cmp(&right_index))
                    });
                    for &row_index in ranked.iter().take(*count) {
                        selected[row_index] = true;
                    }
                }
                rows = rows
                    .into_iter()
                    .enumerate()
                    .filter_map(|(index, row)| selected[index].then_some(row))
                    .collect();
            }
            Transform::Smooth { field, group_by } => {
                let values: Vec<f64> = rows
                    .iter()
                    .map(|row| match row.get(field) {
                        Some(Datum::Number(value)) => Ok(*value),
                        _ => Err(render_error(
                            base.clone().field("field"),
                            format!("smooth requires numeric values in field {field:?}"),
                        )),
                    })
                    .collect::<Result<_, _>>()?;
                // Smooth within each series/group partition in row order.
                let groups = partition_indices(spec, &rows, &base, group_by)?;
                let mut smoothed = vec![0.0; rows.len()];
                for (_, indices) in groups {
                    for (position, &index) in indices.iter().enumerate() {
                        let start = position.saturating_sub(1);
                        let end = (position + 2).min(indices.len());
                        let window = &indices[start..end];
                        let total: f64 = window.iter().map(|&item| values[item]).sum();
                        smoothed[index] = total / window.len() as f64;
                    }
                }
                for (row, value) in rows.iter_mut().zip(smoothed) {
                    row.fields.insert(field.clone(), Datum::Number(value));
                }
            }
        }
    }

    Ok(Evaluated { rows, rows_in })
}

fn delta_field_diagnostics(row: &Row, path: &Path, errors: &mut Vec<Diagnostic>) {
    if row.id.is_empty() {
        errors.push(Diagnostic {
            path: path.clone().field("id"),
            code: Code::EmptyRowId,
            message: "row id is empty".to_string(),
        });
    }
    let Value::Map(pairs) = &row.fields else {
        errors.push(Diagnostic {
            path: path.clone().field("fields"),
            code: Code::RowFieldsNotMap,
            message: "row fields must be a map".to_string(),
        });
        return;
    };
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for (key, value) in pairs {
        let field_path = path.clone().field("fields").field(key.clone());
        if key.is_empty() {
            errors.push(Diagnostic {
                path: field_path,
                code: Code::EmptyFieldName,
                message: "field name is empty".to_string(),
            });
            continue;
        }
        if !seen.insert(key.as_str()) {
            errors.push(Diagnostic {
                path: field_path,
                code: Code::DuplicateRowField,
                message: format!("field {key:?} appears more than once in the same row"),
            });
            continue;
        }
        if matches!(value, Value::Bytes(_) | Value::List(_) | Value::Map(_)) {
            errors.push(Diagnostic {
                path: field_path,
                code: Code::RowFieldNotScalar,
                message: format!("field {key:?} must be a scalar value"),
            });
        } else if let Value::Float(f) = value
            && !f.is_finite()
        {
            errors.push(Diagnostic {
                path: field_path,
                code: Code::NonFiniteNumber,
                message: format!("field {key:?} holds a non-finite number"),
            });
        }
    }
}

impl Data {
    /// Apply a data delta by row id (ADR 0009). The delta is atomic: every error is collected
    /// first and the table is left unchanged when any diagnostic is produced.
    pub fn apply_delta(&mut self, delta: &DataDelta) -> Result<(), ValidationErrors> {
        let mut errors: Vec<Diagnostic> = Vec::new();
        let base = Path::new().field("delta");
        let existing: BTreeSet<String> = self.rows.iter().map(|row| row.id.clone()).collect();
        let append_ids: BTreeSet<&str> = delta.append.iter().map(|row| row.id.as_str()).collect();
        let update_ids: BTreeSet<&str> = delta.update.iter().map(|row| row.id.as_str()).collect();
        let remove_ids: BTreeSet<&str> = delta.remove.iter().map(String::as_str).collect();

        let mut seen_append: BTreeSet<&str> = BTreeSet::new();
        for (index, row) in delta.append.iter().enumerate() {
            let path = base.clone().field("append").index(index);
            delta_field_diagnostics(row, &path, &mut errors);
            if row.id.is_empty() {
                continue;
            }
            if existing.contains(&row.id) {
                errors.push(Diagnostic {
                    path: path.clone().field("id"),
                    code: Code::DuplicateRowId,
                    message: format!("row id {:?} already exists in the table", row.id),
                });
            }
            if !seen_append.insert(row.id.as_str()) {
                errors.push(Diagnostic {
                    path: path.clone().field("id"),
                    code: Code::DuplicateRowId,
                    message: format!("row id {:?} appears more than once in append", row.id),
                });
            }
            if remove_ids.contains(row.id.as_str()) || update_ids.contains(row.id.as_str()) {
                errors.push(Diagnostic {
                    path: path.clone().field("id"),
                    code: Code::ConflictingDeltaRow,
                    message: format!(
                        "row id {:?} appears in more than one section of the delta",
                        row.id
                    ),
                });
            }
        }

        let mut seen_update: BTreeSet<&str> = BTreeSet::new();
        for (index, row) in delta.update.iter().enumerate() {
            let path = base.clone().field("update").index(index);
            delta_field_diagnostics(row, &path, &mut errors);
            if row.id.is_empty() {
                continue;
            }
            if !existing.contains(&row.id) {
                errors.push(Diagnostic {
                    path: path.clone().field("id"),
                    code: Code::UnknownRowId,
                    message: format!("row id {:?} does not exist", row.id),
                });
            }
            if !seen_update.insert(row.id.as_str()) {
                errors.push(Diagnostic {
                    path: path.clone().field("id"),
                    code: Code::DuplicateRowId,
                    message: format!("row id {:?} appears more than once in update", row.id),
                });
            }
            if remove_ids.contains(row.id.as_str()) || append_ids.contains(row.id.as_str()) {
                errors.push(Diagnostic {
                    path: path.clone().field("id"),
                    code: Code::ConflictingDeltaRow,
                    message: format!(
                        "row id {:?} appears in more than one section of the delta",
                        row.id
                    ),
                });
            }
        }

        let mut seen_remove: BTreeSet<&str> = BTreeSet::new();
        for (index, id) in delta.remove.iter().enumerate() {
            let path = base.clone().field("remove").index(index);
            if id.is_empty() {
                errors.push(Diagnostic {
                    path: path.clone(),
                    code: Code::EmptyRowId,
                    message: "row id is empty".to_string(),
                });
                continue;
            }
            if !existing.contains(id) {
                errors.push(Diagnostic {
                    path: path.clone(),
                    code: Code::UnknownRowId,
                    message: format!("row id {id:?} does not exist"),
                });
            }
            if !seen_remove.insert(id.as_str()) {
                errors.push(Diagnostic {
                    path: path.clone(),
                    code: Code::DuplicateRowId,
                    message: format!("row id {id:?} appears more than once in remove"),
                });
            }
            if append_ids.contains(id.as_str()) || update_ids.contains(id.as_str()) {
                errors.push(Diagnostic {
                    path,
                    code: Code::ConflictingDeltaRow,
                    message: format!("row id {id:?} appears in more than one section of the delta"),
                });
            }
        }

        if !errors.is_empty() {
            return Err(ValidationErrors::from(errors));
        }

        self.rows.extend(delta.append.iter().cloned());
        for updated in &delta.update {
            if let Some(existing) = self.rows.iter_mut().find(|row| row.id == updated.id) {
                existing.fields = updated.fields.clone();
            }
        }
        if !delta.remove.is_empty() {
            self.rows.retain(|row| !delta.remove.contains(&row.id));
        }
        Ok(())
    }
}
