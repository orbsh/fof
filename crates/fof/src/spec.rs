//! The typed spec (ADR 0007).
//!
//! Every struct is closed: unknown keys are refused rather than ignored. Enums are closed
//! vocabularies; the open parts of the grammar are row field values and filter literals, which
//! use [`acc::Value`] — the world's single value tree.

pub use acc::Value;
use serde::{Deserialize, Serialize};

#[cfg(feature = "schema")]
use schemars::JsonSchema;

/// A complete figure description. Data is inline in the first revision (ADR 0007).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// The coordinate system of the figure.
    pub coordinate: Coordinate,
    /// The rows the figure draws. Row identity is `data.id`.
    pub data: Data,
    /// Transforms applied to the rows, in order, before encoding.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transforms: Vec<Transform>,
    /// Explicit series grouping; never inferred from a channel (ADR 0002).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series: Option<Series>,
    /// Presentation switches the reader may use (ADR 0009); absent = no switches offered.
    #[serde(default, skip_serializing_if = "Presentation::is_empty")]
    pub presentation: Presentation,
    /// Interaction offered to the reader (ADR 0010); absent = no interaction offered.
    #[serde(default, skip_serializing_if = "Interaction::is_empty")]
    pub interaction: Interaction,
    /// The mark the figure draws.
    pub mark: Mark,
    /// Channel → field mapping.
    pub encoding: Encoding,
    /// Display style for line marks: fill under the path, visual smoothing and closing.
    #[serde(default, skip_serializing_if = "LineStyle::is_default")]
    pub line: LineStyle,
    /// Optional v2 axis layout modifiers (weighted category bands and unit value extent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_layout: Option<AxisLayout>,
}

/// One normalised `0..=1` category interval for explicit category layout.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CategoryInterval {
    pub start: f64,
    pub end: f64,
}

/// v2 axis layout modifiers: weighted category band widths and a unit/full value extent.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AxisLayout {
    /// Numeric field whose per-category sum weights the category band widths (pie B).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_weights: Option<String>,
    /// Treat the value axis as the full 0..1 radial extent (polar bar / donut rings).
    #[serde(default)]
    pub unit_extent: bool,
    /// Optional category band occupancy fraction (0..=1); default 0.9 for uniform bands and
    /// 1.0 for weighted bands. Lower values open gaps between category bands/slices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub band_occupancy: Option<f64>,
    /// Swap the x and y channels before rendering (turns a vertical bar into a horizontal bar
    /// and flips line/point axes without rewriting the encoding).
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip: bool,
    /// Optional explicit normalised `0..=1` category intervals `(start, end)` in domain order;
    /// allows unequal category widths and arbitrary gaps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_intervals: Option<Vec<CategoryInterval>>,
}

/// Display style for line marks (v2: `area` is a line style, not a separate mark).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LineStyle {
    /// Fill the area between the line and its baseline/stack base/closed polygon. The fill is
    /// always translucent (alpha scaled to 30%); the line stroke is always painted on top.
    #[serde(default)]
    pub fill: bool,
    /// Smooth the visual path (data values stay unchanged): cartesian lines use Steffen monotone
    /// cubic Hermite (d3 `curveMonotoneX`, the scheme AntV G2 v5 uses for smooth lines); polar
    /// lines use centripetal Catmull-Rom (d3 `curveCatmullRomClosed`).
    #[serde(default = "default_smooth")]
    pub smooth: bool,
    /// Close the path back to its first point (for example a radar outline).
    #[serde(default)]
    pub closed: bool,
}

fn default_smooth() -> bool {
    true
}

impl Default for LineStyle {
    fn default() -> Self {
        Self {
            fill: false,
            smooth: true,
            closed: false,
        }
    }
}

impl LineStyle {
    pub fn is_default(&self) -> bool {
        !self.fill && self.smooth && !self.closed
    }
}

impl Mark {
    /// Whether a fill option applies to this mark (bar/line/point/rect/text).
    pub fn supports_fill(self) -> bool {
        !matches!(self, Mark::Rule)
    }

    /// Whether a stroke option applies to this mark (bar/line/rect/rule).
    pub fn supports_stroke(self) -> bool {
        matches!(self, Mark::Bar | Mark::Line | Mark::Rect | Mark::Rule)
    }
}

impl Spec {
    /// Default fill state for a mark before reader overrides: line uses `line.fill` in the spec;
    /// bars, rects, points and text fill by default; rules do not fill.
    pub fn default_fill(&self, mark: Mark) -> bool {
        match mark {
            Mark::Line => self.line.fill,
            Mark::Rule => false,
            Mark::Bar | Mark::Point | Mark::Rect | Mark::Text => true,
        }
    }

    /// Default stroke state for a mark before reader overrides: lines and rules stroke by
    /// default; bars/rects/points/text add a stroke only when explicitly requested.
    pub fn default_stroke(&self, mark: Mark) -> bool {
        matches!(mark, Mark::Line | Mark::Rule)
    }
}

/// Coordinate systems: cartesian (x→horizontal, y→vertical) and polar (x→angle, y→radius).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Coordinate {
    Cartesian,
    Polar,
}

/// Mark vocabulary (ADR 0003): the common-sense names, not GoG literals or preset chart names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    Bar,
    Line,
    Point,
    Rect,
    Rule,
    Text,
}

/// The inline data table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub rows: Vec<Row>,
}

/// One data row: a caller-assigned id and its open field map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// Row identity. Non-empty and unique within the data table.
    pub id: String,
    /// Field values: an `acc::Value` map of scalar values.
    #[cfg_attr(feature = "schema", schemars(with = "serde_json::Value"))]
    pub fields: Value,
}

/// Explicit series identity: rows sharing this field's value belong to one series.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Series {
    pub field: String,
}

/// Channel → field mapping.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Encoding {
    pub x: Channel,
    pub y: Channel,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Channel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<Channel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<Channel>,
    /// Label field for the `text` mark.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<Channel>,
}

/// A channel binding: a field and the scale type that maps it to the channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Channel {
    pub field: String,
    pub scale: ScaleType,
}

/// Scale vocabulary (ADR 0003). The scale type is declared, never inferred from the data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ScaleType {
    Linear,
    Log,
    Sqrt,
    Time,
    Band,
    Point,
}

/// The closed transform set (ADR 0003).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Transform {
    Filter {
        predicate: Predicate,
    },
    Sort {
        keys: Vec<SortKey>,
    },
    Aggregate {
        group_by: Vec<String>,
        ops: Vec<AggregateOp>,
    },
    Stack {
        axis: LayoutAxis,
    },
    Dodge {
        axis: LayoutAxis,
    },
    Smooth {
        field: String,
        /// Extra partition fields combined with the declared `series` field (ADR 0095).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        group_by: Vec<String>,
    },
    /// Quantise a numeric field into lower bin edges written to `as` (ADR 0043).
    Bin {
        field: String,
        step: f64,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
    },
    /// Wide-to-long fold: one output row per selected field per input row (ADR 0044).
    Fold {
        fields: Vec<String>,
        key: String,
        value: String,
    },
    /// Rolling window aggregate within each series (ADR 0045).
    Window {
        field: String,
        size: f64,
        op: AggregateKind,
        /// Quantile level in `0..=1` for the `quantile` op (ADR 0109).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        q: Option<f64>,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
        /// Window placement relative to the current row (default `trailing`, ADR 0069).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        align: Option<WindowAlign>,
        /// Extra partition fields combined with the declared `series` field (ADR 0089).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        group_by: Vec<String>,
    },
    /// Running sum within each series in row order (ADR 0049).
    Cumsum {
        field: String,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
        /// Extra partition fields combined with the declared `series` field (ADR 0090).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        group_by: Vec<String>,
    },
    /// Running maximum within each series in row order (ADR 0087).
    Cummax {
        field: String,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
        /// Extra partition fields combined with the declared `series` field (ADR 0090).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        group_by: Vec<String>,
    },
    /// Running minimum within each series in row order (ADR 0087).
    Cummin {
        field: String,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
        /// Extra partition fields combined with the declared `series` field (ADR 0090).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        group_by: Vec<String>,
    },
    /// Running product within each series in row order (ADR 0088).
    Cumprod {
        field: String,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
        /// Extra partition fields combined with the declared `series` field (ADR 0090).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        group_by: Vec<String>,
    },
    /// Divide a numeric field by the sum of its group (ADR 0053).
    Normalize {
        field: String,
        /// Fields that define each denominator group (empty = whole table).
        group_by: Vec<String>,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
    },
    /// Difference from the previous row within each series (ADR 0054).
    Diff {
        field: String,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
        /// Extra partition fields combined with the declared `series` field (ADR 0092).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        group_by: Vec<String>,
    },
    /// Keep `count` rows in current order, optionally starting after `offset` rows (ADR 0057,
    /// offset M72 / ADR 0078).
    Limit {
        count: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        offset: Option<usize>,
    },
    /// Keep up to `count` rows per series/group partition ranked by a field (ADR 0104).
    TopN {
        field: String,
        count: usize,
        /// Ranking direction; omitted defaults to `desc` (largest first).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<SortOrder>,
        /// Extra partition fields combined with the declared `series` field (ADR 0104).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        group_by: Vec<String>,
    },
    /// Clamp a numeric field to an optional minimum/maximum (ADR 0075).
    Clamp {
        field: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<f64>,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
    },
    /// Round a numeric field to a fixed number of decimal digits (ADR 0098).
    Round {
        field: String,
        digits: u32,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
    },
    /// Standardize a numeric field to zero mean and unit population standard deviation within
    /// each group (ADR 0100).
    #[serde(rename = "zscore")]
    ZScore {
        field: String,
        /// Fields that define each standardization group (empty = whole table).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        group_by: Vec<String>,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
    },
    /// Convert a numeric field to its percentage share of its group sum (ADR 0102).
    Percent {
        field: String,
        /// Fields that define each percentage group (empty = whole table).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        group_by: Vec<String>,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
    },
    /// Exponential moving average within each series/group partition (ADR 0099).
    Ewma {
        field: String,
        alpha: f64,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
        /// Extra partition fields combined with the declared `series` field (ADR 0099).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        group_by: Vec<String>,
    },
    /// Ordinal rank within each group by a numeric field (ADR 0058).
    Rank {
        field: String,
        order: SortOrder,
        /// Fields that define each ranking group (empty = whole table).
        group_by: Vec<String>,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
    },
    /// Value from an earlier row within each series (ADR 0061).
    Lag {
        field: String,
        offset: f64,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
        /// Extra partition fields combined with the declared `series` field (ADR 0092).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        group_by: Vec<String>,
    },
    /// Rename a field in place, preserving row ids and values (ADR 0068).
    Rename {
        from: String,
        to: String,
    },
    /// Keep only the listed fields in every row, preserving row ids and order (ADR 0071).
    Select {
        fields: Vec<String>,
    },
    /// Remove the listed fields from every row, preserving the remaining fields (ADR 0073).
    Drop {
        fields: Vec<String>,
    },
    /// Keep the first row for each distinct tuple of listed fields (ADR 0076).
    Dedupe {
        fields: Vec<String>,
    },
    /// Fill null or missing numeric values with a constant (ADR 0079).
    Fill {
        field: String,
        value: f64,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
    },
    /// Natural logarithm of a positive numeric field (ADR 0105).
    Log {
        field: String,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
    },
    /// Natural exponential of a finite numeric field (ADR 0106).
    Exp {
        field: String,
        /// Output field name.
        #[serde(rename = "as")]
        output: String,
    },
    /// Drop rows where any listed field is null or missing (ADR 0081).
    DropNull {
        fields: Vec<String>,
    },
    /// Reverse the current row order (ADR 0082).
    Reverse,
    /// Keep every `stride`-th row starting at the first row (ADR 0085).
    Sample {
        stride: usize,
    },
}

/// A row predicate for `filter`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Predicate {
    Compare {
        field: String,
        cmp: CompareOp,
        #[cfg_attr(feature = "schema", schemars(with = "serde_json::Value"))]
        value: Value,
    },
    And {
        clauses: Vec<Predicate>,
    },
    Or {
        clauses: Vec<Predicate>,
    },
    Not {
        clause: Box<Predicate>,
    },
    /// Match rows where the field is null or missing (ADR 0084).
    IsNull {
        field: String,
    },
    /// Match rows where the field is present and not null (ADR 0084).
    NotNull {
        field: String,
    },
    /// Match rows whose field equals any listed scalar value (ADR 0093).
    In {
        field: String,
        #[cfg_attr(feature = "schema", schemars(with = "Vec<serde_json::Value>"))]
        values: Vec<Value>,
    },
    /// Match string fields against a wildcard pattern (`*`, `?`), anchored (ADR 0094);
    /// optional case-insensitive matching (ADR 0101).
    Like {
        field: String,
        pattern: String,
        #[serde(default, skip_serializing_if = "is_false")]
        ignore_case: bool,
    },
    /// Match numeric fields within an inclusive `low..=high` range (ADR 0096).
    Between {
        field: String,
        low: f64,
        high: f64,
    },
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// Comparison operators for `filter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum CompareOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

/// One sort key for `sort`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SortKey {
    pub field: String,
    pub order: SortOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    Asc,
    Desc,
}

/// One aggregate output for `aggregate`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AggregateOp {
    pub op: AggregateKind,
    /// Input field; optional only for `count`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// Quantile level in `0..=1` for the `quantile` op (ADR 0109).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<f64>,
    /// Output field name.
    #[serde(rename = "as")]
    pub output: String,
}

/// Placement of a rolling window relative to the current row (ADR 0069).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum WindowAlign {
    Trailing,
    Centered,
    Leading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum AggregateKind {
    Count,
    Sum,
    Mean,
    Median,
    Min,
    Max,
    First,
    Last,
    Variance,
    StdDev,
    CountDistinct,
    Mode,
    Range,
    Product,
    Quantile,
}

/// The position axis a layout transform acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum LayoutAxis {
    X,
    Y,
}

impl Encoding {
    /// The declared channels with their spelling in the spec path.
    pub fn channels(&self) -> [(&'static str, Option<&Channel>); 6] {
        [
            ("x", Some(&self.x)),
            ("y", Some(&self.y)),
            ("color", self.color.as_ref()),
            ("size", self.size.as_ref()),
            ("shape", self.shape.as_ref()),
            ("text", self.text.as_ref()),
        ]
    }
}

/// Presentation metadata retained in specs. Display switches are universal in v2 (every chart
/// exposes all coordinates/marks/stack modes and the initial spec choice is only a recommendation),
/// so this field no longer gates the reader's choices.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Presentation {
    /// Coordinates the reader may switch to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub coordinates: Vec<Coordinate>,
    /// Marks the reader may switch to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    /// Stack modes the reader may switch to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stack: Vec<StackMode>,
}

impl Presentation {
    /// True when no switch is offered.
    pub fn is_empty(&self) -> bool {
        self.coordinates.is_empty() && self.marks.is_empty() && self.stack.is_empty()
    }
}

/// The reader's stacking presentation choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum StackMode {
    Off,
    X,
    Y,
}

/// A data delta applied to a row table by id (ADR 0009). Rows are never resent whole:
/// `append` adds new rows, `update` replaces an existing row's fields in place, `remove`
/// drops rows by id. A delta is applied atomically: any invalid reference leaves the table
/// unchanged.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DataDelta {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub append: Vec<Row>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub update: Vec<Row>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remove: Vec<String>,
}

/// How many rows a click may select when selection is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SelectMode {
    Single,
    Multi,
}

/// Tooltip declaration (ADR 0038): the row fields a host may show in a tooltip. The engine
/// derives no tooltip unless the spec declares one.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Tooltip {
    /// Field names shown as label/value entries, in declared order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<String>,
    /// Optional field name shown as the tooltip title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// Interaction offered to the reader (ADR 0002, ADR 0010). The engine ships no defaults: an
/// empty interaction offers no hover, selection or brush.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Interaction {
    /// Selection mode; absent means marks are not selectable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub select: Option<SelectMode>,
    /// Whether pointer hover reports the row under the pointer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hover: bool,
    /// Position axis a range brush may operate on; absent means no brush. Must be linear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brush: Option<LayoutAxis>,
    /// Tooltip content declaration; absent means no tooltip layout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<Tooltip>,
}

impl Interaction {
    /// True when no interaction is offered.
    pub fn is_empty(&self) -> bool {
        self.select.is_none() && !self.hover && self.brush.is_none() && self.tooltip.is_none()
    }
}
