//! Structural and semantic validation of a [`Spec`], with paths in every diagnostic.
//!
//! Validation runs without data-dependent defaults: every referenced field must exist and be
//! non-null in every row, scale types are checked against the channel and the values, and the
//! transform pipeline's output fields feed the next transform and the encoding.

use crate::spec::{
    AggregateKind, Channel, Coordinate, Data, Encoding, LayoutAxis, Mark, Predicate, ScaleType,
    Spec, Transform,
};
use acc::Value;
use std::fmt;
use std::ops::Deref;

/// One step of a diagnostic path.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PathSegment {
    /// A named object key (`encoding`, `x`, `field`, ...).
    Field(String),
    /// A list index (`rows[2]`).
    Index(usize),
}

/// A location inside a spec, rendered as `encoding.x.field`, `data.rows[2].id`, ...
#[derive(Debug, Clone, PartialEq, Eq, Default, Hash)]
pub struct Path {
    segments: Vec<PathSegment>,
}

impl Path {
    /// An empty path (the spec root).
    pub fn new() -> Self {
        Self::default()
    }

    /// Append a named key.
    pub fn field(mut self, name: impl Into<String>) -> Self {
        self.segments.push(PathSegment::Field(name.into()));
        self
    }

    /// Append a list index.
    pub fn index(mut self, index: usize) -> Self {
        self.segments.push(PathSegment::Index(index));
        self
    }

    /// The path segments in order.
    pub fn segments(&self) -> &[PathSegment] {
        &self.segments
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.segments.is_empty() {
            return f.write_str("spec");
        }
        for (i, segment) in self.segments.iter().enumerate() {
            match segment {
                PathSegment::Field(name) => {
                    if i > 0 {
                        f.write_str(".")?;
                    }
                    f.write_str(name)?;
                }
                PathSegment::Index(index) => write!(f, "[{index}]")?,
            }
        }
        Ok(())
    }
}

/// Machine-readable diagnostic code. The spelling is stable snake_case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Code {
    EmptyRowId,
    DuplicateRowId,
    RowFieldsNotMap,
    RowFieldNotScalar,
    DuplicateRowField,
    NonFiniteNumber,
    EmptyFieldName,
    UnknownField,
    FieldMissingInRows,
    FieldHasNullValues,
    ScaleRequiresNumeric,
    ScaleRequiresNonNegative,
    ScaleNotAllowed,
    BarNeedsBandScale,
    EmptySortKeys,
    EmptyAggregateOps,
    EmptyAggregateOutput,
    DuplicateAggregateOutput,
    AggregateFieldRequired,
    AggregateRequiresNumeric,
    EmptyPredicateClauses,
    EmptyPredicateValues,
    BetweenRequiresNumeric,
    InvalidBetweenRange,
    LiteralNotScalar,
    TransformAxisScale,
    UnknownRowId,
    ConflictingDeltaRow,
    BrushRequiresLinear,
    ScaleRequiresPositive,
    ScaleRequiresTime,
    EmptyTooltipFields,
    InvalidBinStep,
    EmptyBinOutput,
    DuplicateBinOutput,
    BinRequiresNumeric,
    EmptyFoldFields,
    DuplicateFoldField,
    EmptyFoldOutput,
    FoldOutputCollision,
    InvalidWindowSize,
    EmptyWindowOutput,
    DuplicateWindowOutput,
    WindowRequiresNumeric,
    DuplicateWindowGroupField,
    DuplicateCumulativeGroupField,
    DuplicateGroupByField,
    EmptyCumsumOutput,
    DuplicateCumsumOutput,
    CumsumRequiresNumeric,
    EmptyCumulativeExtremeOutput,
    DuplicateCumulativeExtremeOutput,
    CumulativeExtremeRequiresNumeric,
    EmptyCumprodOutput,
    DuplicateCumprodOutput,
    CumprodRequiresNumeric,
    EmptyNormalizeOutput,
    DuplicateNormalizeOutput,
    NormalizeRequiresNumeric,
    EmptyDiffOutput,
    DuplicateDiffOutput,
    DiffRequiresNumeric,
    InvalidLimitCount,
    InvalidTopNCount,
    EmptyRankOutput,
    DuplicateRankOutput,
    RankRequiresNumeric,
    InvalidLagOffset,
    EmptyLagOutput,
    DuplicateLagOutput,
    LagRequiresNumeric,
    EmptyRenameTarget,
    DuplicateRenameTarget,
    EmptySelectFields,
    DuplicateSelectField,
    EmptyDropFields,
    DuplicateDropField,
    ClampRequiresNumeric,
    ClampRequiresBound,
    InvalidClampBounds,
    RoundRequiresNumeric,
    InvalidRoundDigits,
    EmptyRoundOutput,
    DuplicateRoundOutput,
    EwmaRequiresNumeric,
    InvalidEwmaAlpha,
    EmptyEwmaOutput,
    DuplicateEwmaOutput,
    ZScoreRequiresNumeric,
    EmptyZScoreOutput,
    DuplicateZScoreOutput,
    PercentRequiresNumeric,
    EmptyPercentOutput,
    DuplicatePercentOutput,
    LogRequiresPositive,
    EmptyLogOutput,
    DuplicateLogOutput,
    ExpRequiresNumeric,
    EmptyExpOutput,
    DuplicateExpOutput,
    InvalidQuantileQ,
    UnexpectedQuantileQ,
    EmptyClampOutput,
    DuplicateClampOutput,
    EmptyDedupeFields,
    DuplicateDedupeField,
    FillRequiresNumeric,
    InvalidFillValue,
    EmptyFillOutput,
    DuplicateFillOutput,
    EmptyDropNullFields,
    DuplicateDropNullField,
    InvalidSampleStride,
    UnsupportedCoordinateMark,
}

impl Code {
    /// The stable snake_case code string.
    pub fn as_str(self) -> &'static str {
        match self {
            Code::EmptyRowId => "empty_row_id",
            Code::DuplicateRowId => "duplicate_row_id",
            Code::RowFieldsNotMap => "row_fields_not_map",
            Code::RowFieldNotScalar => "row_field_not_scalar",
            Code::DuplicateRowField => "duplicate_row_field",
            Code::NonFiniteNumber => "non_finite_number",
            Code::EmptyFieldName => "empty_field_name",
            Code::UnknownField => "unknown_field",
            Code::FieldMissingInRows => "field_missing_in_rows",
            Code::FieldHasNullValues => "field_has_null_values",
            Code::ScaleRequiresNumeric => "scale_requires_numeric",
            Code::ScaleRequiresNonNegative => "scale_requires_non_negative",
            Code::ScaleNotAllowed => "scale_not_allowed",
            Code::BarNeedsBandScale => "bar_needs_band_scale",
            Code::EmptySortKeys => "empty_sort_keys",
            Code::EmptyAggregateOps => "empty_aggregate_ops",
            Code::EmptyAggregateOutput => "empty_aggregate_output",
            Code::DuplicateAggregateOutput => "duplicate_aggregate_output",
            Code::AggregateFieldRequired => "aggregate_field_required",
            Code::AggregateRequiresNumeric => "aggregate_requires_numeric",
            Code::EmptyPredicateClauses => "empty_predicate_clauses",
            Code::EmptyPredicateValues => "empty_predicate_values",
            Code::BetweenRequiresNumeric => "between_requires_numeric",
            Code::InvalidBetweenRange => "invalid_between_range",
            Code::LiteralNotScalar => "literal_not_scalar",
            Code::TransformAxisScale => "transform_axis_scale",
            Code::UnknownRowId => "unknown_row_id",
            Code::ConflictingDeltaRow => "conflicting_delta_row",
            Code::BrushRequiresLinear => "brush_requires_linear",
            Code::ScaleRequiresPositive => "scale_requires_positive",
            Code::ScaleRequiresTime => "scale_requires_time",
            Code::EmptyTooltipFields => "empty_tooltip_fields",
            Code::InvalidBinStep => "invalid_bin_step",
            Code::EmptyBinOutput => "empty_bin_output",
            Code::DuplicateBinOutput => "duplicate_bin_output",
            Code::BinRequiresNumeric => "bin_requires_numeric",
            Code::EmptyFoldFields => "empty_fold_fields",
            Code::DuplicateFoldField => "duplicate_fold_field",
            Code::EmptyFoldOutput => "empty_fold_output",
            Code::FoldOutputCollision => "fold_output_collision",
            Code::InvalidWindowSize => "invalid_window_size",
            Code::EmptyWindowOutput => "empty_window_output",
            Code::DuplicateWindowOutput => "duplicate_window_output",
            Code::WindowRequiresNumeric => "window_requires_numeric",
            Code::DuplicateWindowGroupField => "duplicate_window_group_field",
            Code::DuplicateCumulativeGroupField => "duplicate_cumulative_group_field",
            Code::DuplicateGroupByField => "duplicate_group_by_field",
            Code::EmptyCumsumOutput => "empty_cumsum_output",
            Code::DuplicateCumsumOutput => "duplicate_cumsum_output",
            Code::CumsumRequiresNumeric => "cumsum_requires_numeric",
            Code::EmptyCumulativeExtremeOutput => "empty_cumulative_extreme_output",
            Code::DuplicateCumulativeExtremeOutput => "duplicate_cumulative_extreme_output",
            Code::CumulativeExtremeRequiresNumeric => "cumulative_extreme_requires_numeric",
            Code::EmptyCumprodOutput => "empty_cumprod_output",
            Code::DuplicateCumprodOutput => "duplicate_cumprod_output",
            Code::CumprodRequiresNumeric => "cumprod_requires_numeric",
            Code::EmptyNormalizeOutput => "empty_normalize_output",
            Code::DuplicateNormalizeOutput => "duplicate_normalize_output",
            Code::NormalizeRequiresNumeric => "normalize_requires_numeric",
            Code::EmptyDiffOutput => "empty_diff_output",
            Code::DuplicateDiffOutput => "duplicate_diff_output",
            Code::DiffRequiresNumeric => "diff_requires_numeric",
            Code::InvalidLimitCount => "invalid_limit_count",
            Code::InvalidTopNCount => "invalid_top_n_count",
            Code::EmptyRankOutput => "empty_rank_output",
            Code::DuplicateRankOutput => "duplicate_rank_output",
            Code::RankRequiresNumeric => "rank_requires_numeric",
            Code::InvalidLagOffset => "invalid_lag_offset",
            Code::EmptyLagOutput => "empty_lag_output",
            Code::DuplicateLagOutput => "duplicate_lag_output",
            Code::LagRequiresNumeric => "lag_requires_numeric",
            Code::EmptyRenameTarget => "empty_rename_target",
            Code::DuplicateRenameTarget => "duplicate_rename_target",
            Code::EmptySelectFields => "empty_select_fields",
            Code::DuplicateSelectField => "duplicate_select_field",
            Code::EmptyDropFields => "empty_drop_fields",
            Code::DuplicateDropField => "duplicate_drop_field",
            Code::ClampRequiresNumeric => "clamp_requires_numeric",
            Code::ClampRequiresBound => "clamp_requires_bound",
            Code::InvalidClampBounds => "invalid_clamp_bounds",
            Code::RoundRequiresNumeric => "round_requires_numeric",
            Code::InvalidRoundDigits => "invalid_round_digits",
            Code::EmptyRoundOutput => "empty_round_output",
            Code::DuplicateRoundOutput => "duplicate_round_output",
            Code::EwmaRequiresNumeric => "ewma_requires_numeric",
            Code::InvalidEwmaAlpha => "invalid_ewma_alpha",
            Code::EmptyEwmaOutput => "empty_ewma_output",
            Code::DuplicateEwmaOutput => "duplicate_ewma_output",
            Code::ZScoreRequiresNumeric => "zscore_requires_numeric",
            Code::EmptyZScoreOutput => "empty_zscore_output",
            Code::DuplicateZScoreOutput => "duplicate_zscore_output",
            Code::PercentRequiresNumeric => "percent_requires_numeric",
            Code::EmptyPercentOutput => "empty_percent_output",
            Code::DuplicatePercentOutput => "duplicate_percent_output",
            Code::LogRequiresPositive => "log_requires_positive",
            Code::EmptyLogOutput => "empty_log_output",
            Code::DuplicateLogOutput => "duplicate_log_output",
            Code::ExpRequiresNumeric => "exp_requires_numeric",
            Code::EmptyExpOutput => "empty_exp_output",
            Code::DuplicateExpOutput => "duplicate_exp_output",
            Code::InvalidQuantileQ => "invalid_quantile_q",
            Code::UnexpectedQuantileQ => "unexpected_quantile_q",
            Code::EmptyClampOutput => "empty_clamp_output",
            Code::DuplicateClampOutput => "duplicate_clamp_output",
            Code::EmptyDedupeFields => "empty_dedupe_fields",
            Code::DuplicateDedupeField => "duplicate_dedupe_field",
            Code::FillRequiresNumeric => "fill_requires_numeric",
            Code::InvalidFillValue => "invalid_fill_value",
            Code::EmptyFillOutput => "empty_fill_output",
            Code::DuplicateFillOutput => "duplicate_fill_output",
            Code::EmptyDropNullFields => "empty_drop_null_fields",
            Code::DuplicateDropNullField => "duplicate_drop_null_field",
            Code::InvalidSampleStride => "invalid_sample_stride",
            Code::UnsupportedCoordinateMark => "unsupported_coordinate_mark",
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One validation diagnostic: where, why (stable code), and what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub path: Path,
    pub code: Code,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {} [{}]", self.path, self.message, self.code)
    }
}

/// All diagnostics from one validation pass, in deterministic order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationErrors {
    diagnostics: Vec<Diagnostic>,
}

impl ValidationErrors {
    /// The diagnostics in order.
    pub fn as_slice(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// True when no diagnostic was produced.
    pub fn is_empty(&self) -> bool {
        self.diagnostics.is_empty()
    }

    /// Number of diagnostics.
    pub fn len(&self) -> usize {
        self.diagnostics.len()
    }

    /// Consume the wrapper and return the diagnostics.
    pub fn into_vec(self) -> Vec<Diagnostic> {
        self.diagnostics
    }
}

impl From<Vec<Diagnostic>> for ValidationErrors {
    fn from(diagnostics: Vec<Diagnostic>) -> Self {
        Self { diagnostics }
    }
}

impl Deref for ValidationErrors {
    type Target = [Diagnostic];

    fn deref(&self) -> &Self::Target {
        &self.diagnostics
    }
}

impl fmt::Display for ValidationErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, diagnostic) in self.diagnostics.iter().enumerate() {
            if i > 0 {
                f.write_str("\n")?;
            }
            write!(f, "{diagnostic}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ValidationErrors {}

/// How a field looks across the rows currently in scope.
#[derive(Debug, Clone, Copy)]
struct Profile {
    present: usize,
    nulls: usize,
    non_numeric: usize,
    non_positive: usize,
    negative: usize,
    invalid_time: usize,
    total: usize,
}

impl Profile {
    fn complete(&self) -> bool {
        self.present == self.total && self.nulls == 0
    }

    fn numeric_all(&self) -> bool {
        self.non_numeric == 0
    }

    fn positive_all(&self) -> bool {
        self.non_numeric == 0 && self.non_positive == 0
    }

    fn non_negative_all(&self) -> bool {
        self.non_numeric == 0 && self.negative == 0
    }

    fn time_all(&self) -> bool {
        self.invalid_time == 0 && self.nulls == 0
    }

    fn numeric(total: usize) -> Self {
        Self {
            present: total,
            nulls: 0,
            non_numeric: 0,
            non_positive: 0,
            negative: 0,
            invalid_time: 0,
            total,
        }
    }

    fn any(total: usize) -> Self {
        Self {
            present: total,
            nulls: 0,
            non_numeric: total,
            non_positive: 0,
            negative: 0,
            invalid_time: total,
            total,
        }
    }
}

type Schema = std::collections::BTreeMap<String, Profile>;

#[derive(Default)]
struct Checker {
    errors: Vec<Diagnostic>,
}

impl Checker {
    fn error(&mut self, path: Path, code: Code, message: impl Into<String>) {
        self.errors.push(Diagnostic {
            path,
            code,
            message: message.into(),
        });
    }
}

fn validate_rows(data: &Data, ck: &mut Checker) -> Schema {
    let total = data.rows.len();
    let mut schema: Schema = Schema::new();
    let mut seen_ids: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();

    for (index, row) in data.rows.iter().enumerate() {
        let row_path = Path::new().field("data").field("rows").index(index);

        if row.id.is_empty() {
            ck.error(
                row_path.clone().field("id"),
                Code::EmptyRowId,
                "row id is empty",
            );
        } else if let Some(first) = seen_ids.get(row.id.as_str()) {
            ck.error(
                row_path.clone().field("id"),
                Code::DuplicateRowId,
                format!("row id {:?} is already used by row {first}", row.id),
            );
        } else {
            seen_ids.insert(row.id.as_str(), index);
        }

        let Value::Map(pairs) = &row.fields else {
            ck.error(
                row_path.clone().field("fields"),
                Code::RowFieldsNotMap,
                "row fields must be a map",
            );
            continue;
        };

        let mut in_row: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for (key, value) in pairs {
            let field_path = row_path.clone().field("fields").field(key.clone());
            if key.is_empty() {
                ck.error(field_path, Code::EmptyFieldName, "field name is empty");
                continue;
            }
            if !in_row.insert(key.as_str()) {
                ck.error(
                    field_path,
                    Code::DuplicateRowField,
                    format!("field {key:?} appears more than once in the same row"),
                );
                continue;
            }
            if matches!(value, Value::Bytes(_) | Value::List(_) | Value::Map(_)) {
                ck.error(
                    field_path,
                    Code::RowFieldNotScalar,
                    format!("field {key:?} must be a scalar value"),
                );
            } else if let Value::Float(f) = value
                && !f.is_finite()
            {
                ck.error(
                    field_path,
                    Code::NonFiniteNumber,
                    format!("field {key:?} holds a non-finite number"),
                );
            }

            let profile = schema.entry(key.clone()).or_insert(Profile {
                present: 0,
                nulls: 0,
                non_numeric: 0,
                non_positive: 0,
                negative: 0,
                invalid_time: 0,
                total,
            });
            profile.present += 1;
            match value {
                Value::Null => profile.nulls += 1,
                Value::Str(s) => {
                    profile.non_numeric += 1;
                    if crate::scale::parse_time_str(s).is_none() {
                        profile.invalid_time += 1;
                    }
                }
                Value::Bool(_) => {
                    profile.non_numeric += 1;
                    profile.invalid_time += 1;
                }
                Value::Int(i) => {
                    if *i <= 0 {
                        profile.non_positive += 1;
                    }
                    if *i < 0 {
                        profile.negative += 1;
                    }
                }
                Value::Uint(u) => {
                    if *u == 0 {
                        profile.non_positive += 1;
                    }
                }
                Value::Float(f) => {
                    if !f.is_finite() || *f <= 0.0 {
                        profile.non_positive += 1;
                    }
                    if *f < 0.0 {
                        profile.negative += 1;
                    }
                    if !f.is_finite() {
                        profile.invalid_time += 1;
                    }
                }
                Value::Bytes(_) | Value::List(_) | Value::Map(_) => {
                    profile.non_numeric += 1;
                    profile.invalid_time += 1;
                }
            }
        }
    }

    schema
}

fn require_field(ck: &mut Checker, schema: &Schema, field: &str, path: Path) -> Option<Profile> {
    if field.is_empty() {
        ck.error(path, Code::EmptyFieldName, "field name is empty");
        return None;
    }
    let Some(profile) = schema.get(field).copied() else {
        ck.error(path, Code::UnknownField, format!("unknown field {field:?}"));
        return None;
    };
    if profile.present < profile.total {
        ck.error(
            path.clone(),
            Code::FieldMissingInRows,
            format!(
                "field {field:?} is missing in {} of {} rows",
                profile.total - profile.present,
                profile.total
            ),
        );
    } else if profile.nulls > 0 {
        ck.error(
            path,
            Code::FieldHasNullValues,
            format!(
                "field {field:?} is null in {} of {} rows",
                profile.nulls, profile.total
            ),
        );
    }
    if profile.complete() {
        Some(profile)
    } else {
        None
    }
}

fn validate_predicate(ck: &mut Checker, schema: &Schema, predicate: &Predicate, path: Path) {
    match predicate {
        Predicate::Compare {
            field,
            cmp: _,
            value,
        } => {
            require_field(ck, schema, field, path.clone().field("field"));
            let literal_ok = match value {
                Value::Bool(_) | Value::Str(_) | Value::Int(_) | Value::Uint(_) => true,
                Value::Float(f) => f.is_finite(),
                Value::Null | Value::Bytes(_) | Value::List(_) | Value::Map(_) => false,
            };
            if !literal_ok {
                if let Value::Float(_) = value {
                    ck.error(
                        path.clone().field("value"),
                        Code::NonFiniteNumber,
                        "filter literal is a non-finite number",
                    );
                } else {
                    ck.error(
                        path.clone().field("value"),
                        Code::LiteralNotScalar,
                        "filter literal must be a non-null scalar",
                    );
                }
            }
        }
        Predicate::And { clauses } | Predicate::Or { clauses } => {
            if clauses.is_empty() {
                ck.error(
                    path.clone(),
                    Code::EmptyPredicateClauses,
                    "predicate clauses must not be empty",
                );
            }
            for (index, clause) in clauses.iter().enumerate() {
                validate_predicate(
                    ck,
                    schema,
                    clause,
                    path.clone().field("clauses").index(index),
                );
            }
        }
        Predicate::Not { clause } => {
            validate_predicate(ck, schema, clause, path.clone().field("clause"));
        }
        Predicate::In { field, values } => {
            require_field(ck, schema, field, path.clone().field("field"));
            if values.is_empty() {
                ck.error(
                    path.clone().field("values"),
                    Code::EmptyPredicateValues,
                    "in predicate needs at least one value",
                );
            }
            for (index, value) in values.iter().enumerate() {
                let value_path = path.clone().field("values").index(index);
                let literal_ok = match value {
                    Value::Bool(_) | Value::Str(_) | Value::Int(_) | Value::Uint(_) => true,
                    Value::Float(f) => f.is_finite(),
                    Value::Null | Value::Bytes(_) | Value::List(_) | Value::Map(_) => false,
                };
                if !literal_ok {
                    if let Value::Float(_) = value {
                        ck.error(
                            value_path,
                            Code::NonFiniteNumber,
                            "filter literal is a non-finite number",
                        );
                    } else {
                        ck.error(
                            value_path,
                            Code::LiteralNotScalar,
                            "filter literal must be a non-null scalar",
                        );
                    }
                }
            }
        }
        Predicate::Like { field, .. } => {
            require_field(ck, schema, field, path.clone().field("field"));
        }
        Predicate::Between { field, low, high } => {
            let field_path = path.clone().field("field");
            if let Some(profile) = require_field(ck, schema, field, field_path.clone())
                && !profile.numeric_all()
            {
                ck.error(
                    field_path,
                    Code::BetweenRequiresNumeric,
                    format!("between requires numeric values in field {field:?}"),
                );
            }
            if !low.is_finite() || !high.is_finite() || low > high {
                ck.error(
                    path.clone(),
                    Code::InvalidBetweenRange,
                    "between requires finite low <= high",
                );
            }
        }
        Predicate::IsNull { field } | Predicate::NotNull { field } => {
            if field.is_empty() {
                ck.error(
                    path.clone().field("field"),
                    Code::EmptyFieldName,
                    "field name is empty",
                );
            } else if !schema.contains_key(field) {
                ck.error(
                    path.clone().field("field"),
                    Code::UnknownField,
                    format!("unknown field {field:?}"),
                );
            }
        }
    }
}

fn validate_group_fields(
    ck: &mut Checker,
    schema: &Schema,
    group_by: &[String],
    base: &Path,
    duplicate: Code,
) {
    let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for (group_index, group_field) in group_by.iter().enumerate() {
        let path = base.clone().field("group_by").index(group_index);
        require_field(ck, schema, group_field, path.clone());
        if !seen.insert(group_field.as_str()) {
            ck.error(
                path,
                duplicate,
                format!("group_by field {group_field:?} appears more than once"),
            );
        }
    }
}

fn validate_quantile_q(ck: &mut Checker, path: Path, op: AggregateKind, q: Option<f64>) {
    match (op, q) {
        (AggregateKind::Quantile, Some(q)) if !q.is_finite() || !(0.0..=1.0).contains(&q) => {
            ck.error(
                path,
                Code::InvalidQuantileQ,
                "quantile q must be finite and in [0, 1]",
            );
        }
        (AggregateKind::Quantile, _) => {}
        (_, Some(_)) => {
            ck.error(
                path,
                Code::UnexpectedQuantileQ,
                "q is only valid for the quantile op",
            );
        }
        (_, None) => {}
    }
}

fn validate_transforms(ck: &mut Checker, spec: &Spec, initial: &Schema) -> Schema {
    let total = spec.data.rows.len();
    let mut schema = initial.clone();

    for (index, transform) in spec.transforms.iter().enumerate() {
        let base = Path::new().field("transforms").index(index);
        match transform {
            Transform::Filter { predicate } => {
                validate_predicate(ck, &schema, predicate, base.field("predicate"));
            }
            Transform::Sort { keys } => {
                if keys.is_empty() {
                    ck.error(
                        base.clone().field("keys"),
                        Code::EmptySortKeys,
                        "sort needs at least one key",
                    );
                }
                for (key_index, key) in keys.iter().enumerate() {
                    require_field(
                        ck,
                        &schema,
                        &key.field,
                        base.clone().field("keys").index(key_index).field("field"),
                    );
                }
            }
            Transform::Aggregate { group_by, ops } => {
                if ops.is_empty() {
                    ck.error(
                        base.clone().field("ops"),
                        Code::EmptyAggregateOps,
                        "aggregate needs at least one op",
                    );
                }
                let mut out: Schema = Schema::new();
                for (group_index, field) in group_by.iter().enumerate() {
                    let path = base.clone().field("group_by").index(group_index);
                    if let Some(profile) = require_field(ck, &schema, field, path.clone()) {
                        if out.contains_key(field) {
                            ck.error(
                                path,
                                Code::DuplicateAggregateOutput,
                                format!("group_by field {field:?} appears more than once"),
                            );
                        } else {
                            out.insert(field.clone(), profile);
                        }
                    }
                }
                for (op_index, op) in ops.iter().enumerate() {
                    let op_path = base.clone().field("ops").index(op_index);
                    let input = match (&op.field, op.op) {
                        (Some(field), _) => {
                            require_field(ck, &schema, field, op_path.clone().field("field"))
                        }
                        (None, AggregateKind::Count) => None,
                        (None, _) => {
                            ck.error(
                                op_path.clone(),
                                Code::AggregateFieldRequired,
                                "this aggregate op requires an input field",
                            );
                            None
                        }
                    };
                    validate_quantile_q(ck, op_path.clone().field("q"), op.op, op.q);
                    if matches!(
                        op.op,
                        AggregateKind::Sum
                            | AggregateKind::Mean
                            | AggregateKind::Median
                            | AggregateKind::Variance
                            | AggregateKind::StdDev
                            | AggregateKind::Range
                            | AggregateKind::Product
                            | AggregateKind::Quantile
                    ) && let Some(profile) = input
                        && !profile.numeric_all()
                        && let Some(field) = &op.field
                    {
                        ck.error(
                            op_path.clone().field("field"),
                            Code::AggregateRequiresNumeric,
                            format!(
                                "aggregate {:?} requires numeric values in field {field:?}",
                                op.op
                            ),
                        );
                    }
                    if op.output.is_empty() {
                        ck.error(
                            op_path.clone().field("as"),
                            Code::EmptyAggregateOutput,
                            "aggregate output name is empty",
                        );
                        continue;
                    }
                    if out.contains_key(&op.output) {
                        ck.error(
                            op_path.clone().field("as"),
                            Code::DuplicateAggregateOutput,
                            format!(
                                "aggregate output {:?} collides with another output column",
                                op.output
                            ),
                        );
                        continue;
                    }
                    let numeric = match op.op {
                        AggregateKind::Count
                        | AggregateKind::Sum
                        | AggregateKind::Mean
                        | AggregateKind::Median
                        | AggregateKind::Variance
                        | AggregateKind::StdDev
                        | AggregateKind::CountDistinct
                        | AggregateKind::Range
                        | AggregateKind::Product
                        | AggregateKind::Quantile => true,
                        AggregateKind::Min
                        | AggregateKind::Max
                        | AggregateKind::First
                        | AggregateKind::Last
                        | AggregateKind::Mode => {
                            input.map(|profile| profile.numeric_all()).unwrap_or(false)
                        }
                    };
                    out.insert(
                        op.output.clone(),
                        if numeric {
                            Profile::numeric(total)
                        } else {
                            Profile::any(total)
                        },
                    );
                }
                schema = out;
            }
            Transform::Stack { axis } | Transform::Dodge { axis } => {
                let (name, channel) = match axis {
                    LayoutAxis::X => ("x", &spec.encoding.x),
                    LayoutAxis::Y => ("y", &spec.encoding.y),
                };
                let path = base.clone().field("axis");
                match (transform, channel.scale) {
                    (Transform::Stack { .. }, ScaleType::Linear)
                    | (Transform::Dodge { .. }, ScaleType::Band | ScaleType::Point) => {}
                    (Transform::Stack { .. }, scale) => {
                        ck.error(
                            path,
                            Code::TransformAxisScale,
                            format!(
                                "stack on {name} needs a linear position scale (axis is {})",
                                scale_name(scale)
                            ),
                        );
                    }
                    (Transform::Dodge { .. }, scale) => {
                        ck.error(
                            path,
                            Code::TransformAxisScale,
                            format!(
                                "dodge on {name} needs a band or point position scale (axis is {})",
                                scale_name(scale)
                            ),
                        );
                    }
                    _ => {}
                }
            }
            Transform::Smooth { field, group_by } => {
                validate_group_fields(ck, &schema, group_by, &base, Code::DuplicateGroupByField);
                require_field(ck, &schema, field, base.clone().field("field"));
            }
            Transform::Bin {
                field,
                step,
                output,
            } => {
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::BinRequiresNumeric,
                        format!("bin requires numeric values in field {field:?}"),
                    );
                }
                if !step.is_finite() || *step <= 0.0 {
                    ck.error(
                        base.clone().field("step"),
                        Code::InvalidBinStep,
                        "bin step must be a finite positive number",
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyBinOutput,
                        "bin output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateBinOutput,
                        format!("bin output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Fold { fields, key, value } => {
                let mut seen: std::collections::BTreeSet<String> =
                    std::collections::BTreeSet::new();
                let mut profiles = Vec::new();
                if fields.is_empty() {
                    ck.error(
                        base.clone().field("fields"),
                        Code::EmptyFoldFields,
                        "fold needs at least one field",
                    );
                }
                for (field_index, field) in fields.iter().enumerate() {
                    let path = base.clone().field("fields").index(field_index);
                    if !seen.insert(field.clone()) {
                        ck.error(
                            path,
                            Code::DuplicateFoldField,
                            format!("fold field {field:?} appears more than once"),
                        );
                        continue;
                    }
                    if let Some(profile) = require_field(ck, &schema, field, path) {
                        profiles.push(profile);
                    }
                }
                if key.is_empty() {
                    ck.error(
                        base.clone().field("key"),
                        Code::EmptyFoldOutput,
                        "fold key name is empty",
                    );
                }
                if value.is_empty() {
                    ck.error(
                        base.clone().field("value"),
                        Code::EmptyFoldOutput,
                        "fold value name is empty",
                    );
                }
                let remaining: std::collections::BTreeSet<&String> =
                    schema.keys().filter(|name| !seen.contains(*name)).collect();
                let mut collision_free = true;
                if !key.is_empty() && !value.is_empty() && key == value {
                    collision_free = false;
                    ck.error(
                        base.clone().field("value"),
                        Code::FoldOutputCollision,
                        "fold key and value must have different names",
                    );
                } else {
                    if !key.is_empty() && remaining.contains(key) {
                        collision_free = false;
                        ck.error(
                            base.clone().field("key"),
                            Code::FoldOutputCollision,
                            format!("fold key {key:?} collides with a surviving field"),
                        );
                    }
                    if !value.is_empty() && remaining.contains(value) {
                        collision_free = false;
                        ck.error(
                            base.clone().field("value"),
                            Code::FoldOutputCollision,
                            format!("fold value {value:?} collides with a surviving field"),
                        );
                    }
                }
                if collision_free {
                    let total_out = total.saturating_mul(fields.len());
                    let mut combined = Profile::numeric(0);
                    combined.present = 0;
                    combined.total = 0;
                    for profile in profiles {
                        combined.present += profile.present;
                        combined.nulls += profile.nulls;
                        combined.non_numeric += profile.non_numeric;
                        combined.non_positive += profile.non_positive;
                        combined.invalid_time += profile.invalid_time;
                        combined.total += profile.total;
                    }
                    let mut out: Schema = schema
                        .iter()
                        .filter(|(name, _)| !seen.contains(*name))
                        .map(|(name, profile)| (name.clone(), *profile))
                        .collect();
                    if !key.is_empty() {
                        out.insert(key.clone(), Profile::any(total_out));
                    }
                    if !value.is_empty() {
                        out.insert(value.clone(), combined);
                    }
                    schema = out;
                }
            }
            Transform::Window {
                field,
                size,
                op,
                q,
                output,
                align: _,
                group_by,
            } => {
                validate_quantile_q(ck, base.clone().field("q"), *op, *q);
                validate_group_fields(
                    ck,
                    &schema,
                    group_by,
                    &base,
                    Code::DuplicateWindowGroupField,
                );
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if !matches!(op, AggregateKind::CountDistinct)
                    && let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::WindowRequiresNumeric,
                        format!("window requires numeric values in field {field:?}"),
                    );
                }
                if !size.is_finite() || *size < 1.0 || size.fract() != 0.0 {
                    ck.error(
                        base.clone().field("size"),
                        Code::InvalidWindowSize,
                        "window size must be a positive integer",
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyWindowOutput,
                        "window output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateWindowOutput,
                        format!("window output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Cumsum {
                field,
                output,
                group_by,
            } => {
                validate_group_fields(
                    ck,
                    &schema,
                    group_by,
                    &base,
                    Code::DuplicateCumulativeGroupField,
                );
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::CumsumRequiresNumeric,
                        format!("cumsum requires numeric values in field {field:?}"),
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyCumsumOutput,
                        "cumsum output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateCumsumOutput,
                        format!("cumsum output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Cumprod {
                field,
                output,
                group_by,
            } => {
                validate_group_fields(
                    ck,
                    &schema,
                    group_by,
                    &base,
                    Code::DuplicateCumulativeGroupField,
                );
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::CumprodRequiresNumeric,
                        format!("cumprod requires numeric values in field {field:?}"),
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyCumprodOutput,
                        "cumprod output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateCumprodOutput,
                        format!("cumprod output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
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
                validate_group_fields(
                    ck,
                    &schema,
                    group_by,
                    &base,
                    Code::DuplicateCumulativeGroupField,
                );
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::CumulativeExtremeRequiresNumeric,
                        format!("{name} requires numeric values in field {field:?}"),
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyCumulativeExtremeOutput,
                        format!("{name} output name is empty"),
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateCumulativeExtremeOutput,
                        format!("{name} output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Round {
                field,
                digits,
                output,
            } => {
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::RoundRequiresNumeric,
                        format!("round requires numeric values in field {field:?}"),
                    );
                }
                if *digits > 12 {
                    ck.error(
                        base.clone().field("digits"),
                        Code::InvalidRoundDigits,
                        "round digits must be at most 12",
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyRoundOutput,
                        "round output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateRoundOutput,
                        format!("round output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::ZScore {
                field,
                group_by,
                output,
            } => {
                validate_group_fields(ck, &schema, group_by, &base, Code::DuplicateGroupByField);
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::ZScoreRequiresNumeric,
                        format!("zscore requires numeric values in field {field:?}"),
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyZScoreOutput,
                        "zscore output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateZScoreOutput,
                        format!("zscore output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Percent {
                field,
                group_by,
                output,
            } => {
                validate_group_fields(ck, &schema, group_by, &base, Code::DuplicateGroupByField);
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::PercentRequiresNumeric,
                        format!("percent requires numeric values in field {field:?}"),
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyPercentOutput,
                        "percent output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicatePercentOutput,
                        format!("percent output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Ewma {
                field,
                alpha,
                output,
                group_by,
            } => {
                validate_group_fields(ck, &schema, group_by, &base, Code::DuplicateGroupByField);
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::EwmaRequiresNumeric,
                        format!("ewma requires numeric values in field {field:?}"),
                    );
                }
                if !alpha.is_finite() || *alpha <= 0.0 || *alpha > 1.0 {
                    ck.error(
                        base.clone().field("alpha"),
                        Code::InvalidEwmaAlpha,
                        "ewma alpha must be finite and in (0, 1]",
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyEwmaOutput,
                        "ewma output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateEwmaOutput,
                        format!("ewma output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Normalize {
                field,
                group_by,
                output,
            } => {
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::NormalizeRequiresNumeric,
                        format!("normalize requires numeric values in field {field:?}"),
                    );
                }
                validate_group_fields(ck, &schema, group_by, &base, Code::DuplicateGroupByField);
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyNormalizeOutput,
                        "normalize output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateNormalizeOutput,
                        format!("normalize output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Diff {
                field,
                output,
                group_by,
            } => {
                validate_group_fields(ck, &schema, group_by, &base, Code::DuplicateGroupByField);
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::DiffRequiresNumeric,
                        format!("diff requires numeric values in field {field:?}"),
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyDiffOutput,
                        "diff output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateDiffOutput,
                        format!("diff output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Reverse => {}
            Transform::Sample { stride } => {
                if *stride == 0 {
                    ck.error(
                        base.clone().field("stride"),
                        Code::InvalidSampleStride,
                        "sample stride must be at least 1",
                    );
                }
            }
            Transform::Limit { count, .. } => {
                if *count == 0 {
                    ck.error(
                        base.clone().field("count"),
                        Code::InvalidLimitCount,
                        "limit count must be at least 1",
                    );
                }
            }
            Transform::TopN {
                field,
                count,
                group_by,
                ..
            } => {
                require_field(ck, &schema, field, base.clone().field("field"));
                validate_group_fields(ck, &schema, group_by, &base, Code::DuplicateGroupByField);
                if *count == 0 {
                    ck.error(
                        base.clone().field("count"),
                        Code::InvalidTopNCount,
                        "top_n count must be at least 1",
                    );
                }
            }
            Transform::Exp { field, output } => {
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::ExpRequiresNumeric,
                        format!("exp requires numeric values in field {field:?}"),
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyExpOutput,
                        "exp output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateExpOutput,
                        format!("exp output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Log { field, output } => {
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.positive_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::LogRequiresPositive,
                        format!("log requires positive numeric values in field {field:?}"),
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyLogOutput,
                        "log output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateLogOutput,
                        format!("log output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::DropNull { fields } => {
                if fields.is_empty() {
                    ck.error(
                        base.clone().field("fields"),
                        Code::EmptyDropNullFields,
                        "drop_null fields are empty",
                    );
                    continue;
                }
                let mut seen = std::collections::BTreeSet::new();
                for (index, field) in fields.iter().enumerate() {
                    let path = base.clone().field("fields").index(index);
                    if !seen.insert(field.clone()) {
                        ck.error(
                            path,
                            Code::DuplicateDropNullField,
                            format!("duplicate drop_null field {field:?}"),
                        );
                        continue;
                    }
                    if field.is_empty() {
                        ck.error(path, Code::EmptyFieldName, "field name is empty");
                    } else if !schema.contains_key(field) {
                        ck.error(path, Code::UnknownField, format!("unknown field {field:?}"));
                    } else if let Some(profile) = schema.get_mut(field) {
                        // Rows with null/missing values are gone, so retained rows are complete
                        // for these fields.
                        profile.present = profile.total;
                        profile.nulls = 0;
                    }
                }
            }
            Transform::Fill {
                field,
                value,
                output,
            } => {
                if field.is_empty() {
                    ck.error(
                        base.clone().field("field"),
                        Code::EmptyFieldName,
                        "field name is empty",
                    );
                } else if let Some(profile) = schema.get(field).copied() {
                    if profile.non_numeric > 0 {
                        ck.error(
                            base.clone().field("field"),
                            Code::FillRequiresNumeric,
                            format!("fill requires numeric values in field {field:?}"),
                        );
                    }
                } else {
                    ck.error(
                        base.clone().field("field"),
                        Code::UnknownField,
                        format!("unknown field {field:?}"),
                    );
                }
                if !value.is_finite() {
                    ck.error(
                        base.clone().field("value"),
                        Code::InvalidFillValue,
                        "fill value must be finite",
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyFillOutput,
                        "fill output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateFillOutput,
                        format!("fill output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Dedupe { fields } => {
                if fields.is_empty() {
                    ck.error(
                        base.clone().field("fields"),
                        Code::EmptyDedupeFields,
                        "dedupe fields are empty",
                    );
                    continue;
                }
                let mut seen = std::collections::BTreeSet::new();
                for (index, field) in fields.iter().enumerate() {
                    let path = base.clone().field("fields").index(index);
                    if !seen.insert(field.clone()) {
                        ck.error(
                            path,
                            Code::DuplicateDedupeField,
                            format!("duplicate dedupe field {field:?}"),
                        );
                        continue;
                    }
                    require_field(ck, &schema, field, path);
                }
            }
            Transform::Drop { fields } => {
                if fields.is_empty() {
                    ck.error(
                        base.clone().field("fields"),
                        Code::EmptyDropFields,
                        "drop fields are empty",
                    );
                    continue;
                }
                let mut seen = std::collections::BTreeSet::new();
                for (index, field) in fields.iter().enumerate() {
                    let path = base.clone().field("fields").index(index);
                    if !seen.insert(field.clone()) {
                        ck.error(
                            path,
                            Code::DuplicateDropField,
                            format!("duplicate dropped field {field:?}"),
                        );
                        continue;
                    }
                    require_field(ck, &schema, field, path);
                    schema.remove(field);
                }
            }
            Transform::Select { fields } => {
                if fields.is_empty() {
                    ck.error(
                        base.clone().field("fields"),
                        Code::EmptySelectFields,
                        "select fields are empty",
                    );
                    continue;
                }
                let mut selected = Schema::new();
                for (index, field) in fields.iter().enumerate() {
                    let path = base.clone().field("fields").index(index);
                    if selected.contains_key(field) {
                        ck.error(
                            path,
                            Code::DuplicateSelectField,
                            format!("duplicate selected field {field:?}"),
                        );
                        continue;
                    }
                    if let Some(profile) = require_field(ck, &schema, field, path) {
                        selected.insert(field.clone(), profile);
                    }
                }
                schema = selected;
            }
            Transform::Rename { from, to } => {
                let profile = require_field(ck, &schema, from, base.clone().field("from"));
                if to.is_empty() {
                    ck.error(
                        base.clone().field("to"),
                        Code::EmptyRenameTarget,
                        "rename target is empty",
                    );
                } else if to != from && schema.contains_key(to) {
                    ck.error(
                        base.clone().field("to"),
                        Code::DuplicateRenameTarget,
                        format!("rename target {to:?} collides with an existing field"),
                    );
                } else if to != from
                    && let Some(profile) = profile
                {
                    schema.remove(from);
                    schema.insert(to.clone(), profile);
                }
            }
            Transform::Lag {
                field,
                output,
                offset,
                group_by,
            } => {
                validate_group_fields(ck, &schema, group_by, &base, Code::DuplicateGroupByField);
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::LagRequiresNumeric,
                        format!("lag requires numeric values in field {field:?}"),
                    );
                }
                if !offset.is_finite() || *offset < 1.0 || offset.fract() != 0.0 {
                    ck.error(
                        base.clone().field("offset"),
                        Code::InvalidLagOffset,
                        "lag offset must be a positive integer",
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyLagOutput,
                        "lag output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateLagOutput,
                        format!("lag output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Clamp {
                field,
                min,
                max,
                output,
            } => {
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::ClampRequiresNumeric,
                        format!("clamp requires numeric values in field {field:?}"),
                    );
                }
                if min.is_none() && max.is_none() {
                    ck.error(
                        base.clone().field("min"),
                        Code::ClampRequiresBound,
                        "clamp requires min or max",
                    );
                }
                for (name, bound) in [("min", min), ("max", max)] {
                    if let Some(value) = bound
                        && !value.is_finite()
                    {
                        ck.error(
                            base.clone().field(name),
                            Code::InvalidClampBounds,
                            format!("clamp {name} must be finite"),
                        );
                    }
                }
                if let (Some(lo), Some(hi)) = (min, max)
                    && lo.is_finite()
                    && hi.is_finite()
                    && lo > hi
                {
                    ck.error(
                        base.clone().field("min"),
                        Code::InvalidClampBounds,
                        "clamp min must not exceed max",
                    );
                }
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyClampOutput,
                        "clamp output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateClampOutput,
                        format!("clamp output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
            Transform::Rank {
                field,
                group_by,
                output,
                ..
            } => {
                let input = require_field(ck, &schema, field, base.clone().field("field"));
                if let Some(profile) = input
                    && !profile.numeric_all()
                {
                    ck.error(
                        base.clone().field("field"),
                        Code::RankRequiresNumeric,
                        format!("rank requires numeric values in field {field:?}"),
                    );
                }
                validate_group_fields(ck, &schema, group_by, &base, Code::DuplicateGroupByField);
                if output.is_empty() {
                    ck.error(
                        base.clone().field("as"),
                        Code::EmptyRankOutput,
                        "rank output name is empty",
                    );
                } else if output != field && schema.contains_key(output) {
                    ck.error(
                        base.clone().field("as"),
                        Code::DuplicateRankOutput,
                        format!("rank output {output:?} collides with an existing field"),
                    );
                } else {
                    schema.insert(output.clone(), Profile::numeric(total));
                }
            }
        }
    }

    schema
}

fn scale_name(scale: ScaleType) -> &'static str {
    match scale {
        ScaleType::Linear => "linear",
        ScaleType::Log => "log",
        ScaleType::Sqrt => "sqrt",
        ScaleType::Time => "time",
        ScaleType::Band => "band",
        ScaleType::Point => "point",
    }
}

fn channel_allows(channel: &str, scale: ScaleType) -> bool {
    match channel {
        "x" | "y" => true,
        "color" => matches!(scale, ScaleType::Linear | ScaleType::Log | ScaleType::Band),
        "size" => matches!(scale, ScaleType::Linear),
        "shape" => matches!(scale, ScaleType::Band),
        "text" => matches!(scale, ScaleType::Band),
        _ => false,
    }
}

fn validate_channel(ck: &mut Checker, name: &str, channel: &Channel, schema: &Schema) {
    let base = Path::new().field("encoding").field(name);
    let Some(profile) = require_field(ck, schema, &channel.field, base.clone().field("field"))
    else {
        return;
    };
    if !channel_allows(name, channel.scale) {
        ck.error(
            base.clone().field("scale"),
            Code::ScaleNotAllowed,
            format!(
                "channel {name} does not allow scale {}",
                scale_name(channel.scale)
            ),
        );
        return;
    }
    if matches!(
        channel.scale,
        ScaleType::Linear | ScaleType::Log | ScaleType::Sqrt
    ) && !profile.numeric_all()
    {
        ck.error(
            base.clone().field("field"),
            Code::ScaleRequiresNumeric,
            format!(
                "{} scale on channel {name} requires numeric values in field {:?}",
                scale_name(channel.scale),
                channel.field
            ),
        );
    }
    if channel.scale == ScaleType::Log && !profile.positive_all() {
        ck.error(
            base.clone().field("field"),
            Code::ScaleRequiresPositive,
            format!(
                "log scale on channel {name} requires positive values in field {:?}",
                channel.field
            ),
        );
    }
    if channel.scale == ScaleType::Sqrt && !profile.non_negative_all() {
        ck.error(
            base.clone().field("field"),
            Code::ScaleRequiresNonNegative,
            format!(
                "sqrt scale on channel {name} requires non-negative values in field {:?}",
                channel.field
            ),
        );
    }
    if channel.scale == ScaleType::Time && !profile.time_all() {
        ck.error(
            base.clone().field("field"),
            Code::ScaleRequiresTime,
            format!(
                "time scale on channel {name} requires ISO-8601 date strings or numeric epoch milliseconds in field {:?}",
                channel.field
            ),
        );
    }
}

fn validate_spec(spec: &Spec) -> Vec<Diagnostic> {
    let mut ck = Checker::default();
    let data_schema = validate_rows(&spec.data, &mut ck);
    let final_schema = validate_transforms(&mut ck, spec, &data_schema);
    let encoding: &Encoding = &spec.encoding;
    for (name, channel) in encoding.channels() {
        if let Some(channel) = channel {
            validate_channel(&mut ck, name, channel, &final_schema);
        }
    }
    if spec.mark == Mark::Bar
        && spec.encoding.x.scale != ScaleType::Band
        && spec.encoding.y.scale != ScaleType::Band
    {
        ck.error(
            Path::new().field("mark"),
            Code::BarNeedsBandScale,
            "bar requires a band scale on x or y",
        );
    }
    if spec.coordinate == Coordinate::Polar {
        if !matches!(spec.mark, Mark::Bar | Mark::Point | Mark::Line) {
            ck.error(
                Path::new().field("mark"),
                Code::UnsupportedCoordinateMark,
                "polar coordinates support only bar, point and line marks",
            );
        }
        if spec.mark == Mark::Bar && spec.encoding.x.scale != ScaleType::Band {
            ck.error(
                Path::new().field("mark"),
                Code::BarNeedsBandScale,
                "polar bar requires a band x scale",
            );
        }
        if !matches!(spec.encoding.y.scale, ScaleType::Linear | ScaleType::Sqrt) {
            ck.error(
                Path::new().field("encoding").field("y").field("scale"),
                Code::ScaleNotAllowed,
                "polar requires a linear or sqrt y scale",
            );
        }
    }
    if let Some(series) = &spec.series {
        require_field(
            &mut ck,
            &final_schema,
            &series.field,
            Path::new().field("series").field("field"),
        );
    }
    if let Some(axis) = spec.interaction.brush {
        let channel = match axis {
            LayoutAxis::X => &spec.encoding.x,
            LayoutAxis::Y => &spec.encoding.y,
        };
        if channel.scale != ScaleType::Linear {
            ck.error(
                Path::new().field("interaction").field("brush"),
                Code::BrushRequiresLinear,
                "brush requires a linear scale on its axis",
            );
        }
    }
    if let Some(tooltip) = &spec.interaction.tooltip {
        let base = Path::new().field("interaction").field("tooltip");
        if tooltip.fields.is_empty() && tooltip.title.is_none() {
            ck.error(
                base.clone(),
                Code::EmptyTooltipFields,
                "tooltip must declare at least one field or a title field",
            );
        }
        if let Some(title) = &tooltip.title {
            require_field(&mut ck, &final_schema, title, base.clone().field("title"));
        }
        for (index, field) in tooltip.fields.iter().enumerate() {
            require_field(
                &mut ck,
                &final_schema,
                field,
                base.clone().field("fields").index(index),
            );
        }
    }
    ck.errors
}

/// Validate a spec. On success `Ok(())`; on failure every diagnostic, each with a path.
pub fn validate(spec: &Spec) -> Result<(), ValidationErrors> {
    let diagnostics = validate_spec(spec);
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(ValidationErrors::from(diagnostics))
    }
}
