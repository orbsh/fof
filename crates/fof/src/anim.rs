//! Scene transitions driven by data rows and a caller-supplied clock (ADR 0018).
//!
//! A transition holds two specs that differ only in their data rows. At any elapsed time the
//! caller gets a fresh scene built from rows whose numeric fields are interpolated between the
//! two frames; non-numeric fields and row identities must match. The library never reads a clock:
//! the caller passes elapsed milliseconds, and a zero duration always returns the target frame.

use crate::scale::{format_time_ms, parse_time_str};
use crate::scene::{Domain, Scene, SceneError, Style, View, build_scene_with};
use crate::spec::{Data, DataDelta, Row, Spec, Value};
use crate::state::ReaderState;
use crate::validate::Path;
use std::collections::BTreeMap;

fn transition_error(field: &str, message: impl Into<String>) -> SceneError {
    SceneError::Render {
        path: Path::new().field("transition").field(field),
        message: message.into(),
    }
}

/// Easing applied to the normalised transition progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Easing {
    Linear,
    EaseOutCubic,
    EaseInOutCubic,
}

impl Easing {
    /// Map a progress value in `0..=1` to an eased progress value.
    pub fn apply(self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::EaseOutCubic => 1.0 - (1.0 - t).powi(3),
            Easing::EaseInOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
        }
    }
}

/// Duration and easing of a transition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionTiming {
    /// Total duration in milliseconds; `0` always returns the target frame (animation off).
    pub duration_ms: f64,
    pub easing: Easing,
}

/// Per-field numeric baselines for entering and exiting rows. Fields not listed default to `0.0`
/// (the ADR 0020 behaviour); a baseline changes where an entering row starts or an exiting row
/// ends instead of zero.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TransitionBaselines {
    /// Start values for numeric fields of entering rows.
    pub enter: BTreeMap<String, f64>,
    /// End values for numeric fields of exiting rows.
    pub exit: BTreeMap<String, f64>,
}

impl TransitionBaselines {
    /// Infer baselines from a built scene's continuous scales. Every numeric field bound to a
    /// channel with a continuous domain (`x`, `y`, or `size`) gets the domain minimum as both
    /// its entering and exiting baseline; discrete scales and non-numeric fields (for example
    /// time strings) are skipped.
    pub fn from_scene(scene: &Scene) -> Self {
        let mut baselines = Self::default();
        for info in &scene.scales {
            let Domain::Continuous { min, .. } = info.domain else {
                continue;
            };
            if !min.is_finite() {
                continue;
            }
            let field = match info.channel.as_str() {
                "x" => Some(scene.encoding.x.field.as_str()),
                "y" => Some(scene.encoding.y.field.as_str()),
                "size" => scene
                    .encoding
                    .size
                    .as_ref()
                    .map(|channel| channel.field.as_str()),
                _ => None,
            };
            let Some(field) = field else {
                continue;
            };
            let mut saw_numeric = false;
            let mut all_numeric = true;
            for row in &scene.rows {
                if let Some(datum) = row.fields.get(field) {
                    match datum.as_number() {
                        Some(number) if number.is_finite() => saw_numeric = true,
                        _ => {
                            all_numeric = false;
                            break;
                        }
                    }
                }
            }
            if !all_numeric || !saw_numeric {
                continue;
            }
            baselines.enter.insert(field.to_string(), min);
            baselines.exit.insert(field.to_string(), min);
        }
        baselines
    }
}

/// A scene transition between two frames whose non-data specs may differ (for example different
/// marks). Endpoint frames are built exactly; intermediate frames pair the two built scenes with
/// [`Scene::morph`].
#[derive(Debug, Clone, PartialEq)]
pub struct MorphTransition {
    pub from: Spec,
    pub to: Spec,
    pub view: View,
    pub style: Style,
    pub state: ReaderState,
    pub timing: TransitionTiming,
}

/// A data transition between two frames with identical row schema.
#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    pub from: Spec,
    pub to: Spec,
    pub view: View,
    pub style: Style,
    pub state: ReaderState,
    pub timing: TransitionTiming,
    pub baselines: TransitionBaselines,
}

fn numeric(value: &Value) -> Option<f64> {
    match value {
        Value::Int(i) => Some(*i as f64),
        Value::Uint(u) => Some(*u as f64),
        Value::Float(f) if f.is_finite() => Some(*f),
        _ => None,
    }
}

fn interpolate_value(from: &Value, to: &Value, t: f64) -> Result<Value, String> {
    match (numeric(from), numeric(to)) {
        (Some(a), Some(b)) => Ok(Value::Float(a + (b - a) * t)),
        _ if from == to => Ok(from.clone()),
        _ => match (from, to) {
            (Value::Str(a), Value::Str(b)) => {
                let (Some(a_ms), Some(b_ms)) = (parse_time_str(a), parse_time_str(b)) else {
                    return Err(
                        "non-numeric fields must match between frames or both be time strings"
                            .to_string(),
                    );
                };
                let ms = a_ms + (b_ms - a_ms) * t;
                let text = format_time_ms(ms)
                    .ok_or_else(|| "interpolated time is outside the calendar range".to_string())?;
                Ok(Value::Str(text))
            }
            _ => Err(
                "non-numeric fields must match between frames or both be time strings".to_string(),
            ),
        },
    }
}

fn interpolate_fields(from: &Value, to: &Value, t: f64) -> Result<Value, SceneError> {
    let (Value::Map(from_map), Value::Map(to_map)) = (from, to) else {
        return Err(transition_error(
            "fields",
            "row fields must be maps in both frames",
        ));
    };
    if from_map.len() != to_map.len() {
        return Err(transition_error(
            "fields",
            "transition rows must declare the same fields in both frames",
        ));
    }
    let from_lookup: BTreeMap<&str, &Value> = from_map
        .iter()
        .map(|(key, value)| (key.as_str(), value))
        .collect();
    let mut out = Vec::with_capacity(to_map.len());
    for (key, to_value) in to_map {
        let Some(from_value) = from_lookup.get(key.as_str()) else {
            return Err(transition_error(
                "fields",
                format!("field {key:?} is missing in the from frame"),
            ));
        };
        let value = interpolate_value(from_value, to_value, t)
            .map_err(|message| transition_error("fields", format!("field {key:?}: {message}")))?;
        out.push((key.clone(), value));
    }
    Ok(Value::Map(out))
}

/// Interpolate the fields of an entering row: numeric fields grow from their enter baseline (zero
/// by default), non-numeric fields take the target value for the whole transition.
fn entering_fields(
    fields: &Value,
    t: f64,
    baselines: &BTreeMap<String, f64>,
) -> Result<Value, SceneError> {
    let Value::Map(map) = fields else {
        return Err(transition_error(
            "fields",
            "row fields must be maps in both frames",
        ));
    };
    let out = map
        .iter()
        .map(|(key, value)| {
            let value = match numeric(value) {
                Some(target) => {
                    let baseline = baselines.get(key).copied().unwrap_or(0.0);
                    Value::Float(baseline + (target - baseline) * t)
                }
                None => value.clone(),
            };
            (key.clone(), value)
        })
        .collect();
    Ok(Value::Map(out))
}

/// Interpolate the fields of an exiting row: numeric fields shrink toward their exit baseline
/// (zero by default), non-numeric fields keep the source value for the whole transition.
fn exiting_fields(
    fields: &Value,
    t: f64,
    baselines: &BTreeMap<String, f64>,
) -> Result<Value, SceneError> {
    let Value::Map(map) = fields else {
        return Err(transition_error(
            "fields",
            "row fields must be maps in both frames",
        ));
    };
    let out = map
        .iter()
        .map(|(key, value)| {
            let value = match numeric(value) {
                Some(source) => {
                    let baseline = baselines.get(key).copied().unwrap_or(0.0);
                    Value::Float(source + (baseline - source) * t)
                }
                None => value.clone(),
            };
            (key.clone(), value)
        })
        .collect();
    Ok(Value::Map(out))
}

fn interpolate_rows(
    from: &[Row],
    to: &[Row],
    t: f64,
    baselines: &TransitionBaselines,
) -> Result<Vec<Row>, SceneError> {
    let from_by_id: BTreeMap<&str, &Row> = from.iter().map(|row| (row.id.as_str(), row)).collect();
    let to_by_id: BTreeMap<&str, &Row> = to.iter().map(|row| (row.id.as_str(), row)).collect();
    if from_by_id.len() != from.len() || to_by_id.len() != to.len() {
        return Err(transition_error(
            "rows",
            "row ids must be unique in both frames",
        ));
    }
    let mut rows = Vec::with_capacity(to.len() + from.len());
    for to_row in to {
        let fields = match from_by_id.get(to_row.id.as_str()) {
            Some(from_row) => {
                if t <= 0.0 {
                    from_row.fields.clone()
                } else if t >= 1.0 {
                    to_row.fields.clone()
                } else {
                    interpolate_fields(&from_row.fields, &to_row.fields, t)?
                }
            }
            None => {
                if t >= 1.0 {
                    to_row.fields.clone()
                } else {
                    entering_fields(&to_row.fields, t, &baselines.enter)?
                }
            }
        };
        rows.push(Row {
            id: to_row.id.clone(),
            fields,
        });
    }
    if t < 1.0 {
        for from_row in from {
            if to_by_id.contains_key(from_row.id.as_str()) {
                continue;
            }
            let fields = if t <= 0.0 {
                from_row.fields.clone()
            } else {
                exiting_fields(&from_row.fields, t, &baselines.exit)?
            };
            rows.push(Row {
                id: from_row.id.clone(),
                fields,
            });
        }
    }
    Ok(rows)
}

fn validate_baselines(
    rows: &[Row],
    exclude: &std::collections::BTreeSet<&str>,
    baselines: &BTreeMap<String, f64>,
    kind: &str,
) -> Result<(), SceneError> {
    let selected: Vec<&Row> = rows
        .iter()
        .filter(|row| !exclude.contains(row.id.as_str()))
        .collect();
    for (field, value) in baselines {
        if !value.is_finite() {
            return Err(transition_error(
                "baselines",
                format!("{kind} baseline for field {field:?} must be finite"),
            ));
        }
        for row in &selected {
            let numeric_value = match &row.fields {
                Value::Map(map) => map
                    .iter()
                    .find(|(key, _)| key == field)
                    .and_then(|(_, value)| numeric(value)),
                _ => None,
            };
            if numeric_value.is_none() {
                return Err(transition_error(
                    "baselines",
                    format!(
                        "{kind} baseline field {field:?} must be numeric in row {:?}",
                        row.id
                    ),
                ));
            }
        }
    }
    Ok(())
}

impl Transition {
    /// Build a transition between two frames. The specs must match except for `data.rows`;
    /// rows present in both frames must have the same field keys and equal non-numeric values.
    /// Rows only in `to` enter from zero numeric values; rows only in `from` exit toward zero.
    pub fn new(
        from: Spec,
        to: Spec,
        view: View,
        style: Style,
        state: ReaderState,
        timing: TransitionTiming,
    ) -> Result<Self, SceneError> {
        validate_timing(&timing)?;
        let mut normalized = from.clone();
        normalized.data = to.data.clone();
        if normalized != to {
            return Err(transition_error(
                "spec",
                "transition specs must match except for data rows",
            ));
        }
        interpolate_rows(
            &from.data.rows,
            &to.data.rows,
            0.5,
            &TransitionBaselines::default(),
        )?;
        Ok(Self {
            from,
            to,
            view,
            style,
            state,
            timing,
            baselines: TransitionBaselines::default(),
        })
    }

    /// Build a transition from `from` to the frame produced by applying `delta` to `from`'s
    /// inline data rows. Invalid deltas return `SceneError::Invalid` with the delta diagnostics,
    /// leaving `from` untouched (the delta is applied to a clone).
    pub fn from_delta(
        from: &Spec,
        delta: &DataDelta,
        view: View,
        style: Style,
        state: ReaderState,
        timing: TransitionTiming,
    ) -> Result<Self, SceneError> {
        let mut target = from.clone();
        target
            .data
            .apply_delta(delta)
            .map_err(SceneError::Invalid)?;
        Self::new(from.clone(), target, view, style, state, timing)
    }

    /// Replace the per-field enter/exit baselines. Baseline values must be finite, and each
    /// listed field must be numeric in every entering (for `enter`) or exiting (for `exit`) row
    /// of this transition. When there are no entering/exiting rows the field check is skipped
    /// and only finiteness is checked.
    pub fn with_baselines(mut self, baselines: TransitionBaselines) -> Result<Self, SceneError> {
        let from_ids: std::collections::BTreeSet<&str> = self
            .from
            .data
            .rows
            .iter()
            .map(|row| row.id.as_str())
            .collect();
        let to_ids: std::collections::BTreeSet<&str> = self
            .to
            .data
            .rows
            .iter()
            .map(|row| row.id.as_str())
            .collect();
        validate_baselines(&self.to.data.rows, &from_ids, &baselines.enter, "entering")?;
        validate_baselines(&self.from.data.rows, &to_ids, &baselines.exit, "exiting")?;
        self.baselines = baselines;
        Ok(self)
    }

    /// Build the scene for an elapsed time in milliseconds. Values outside the duration clamp to
    /// the endpoints; a zero duration always returns the target frame. The clock belongs to the
    /// caller, so tests can disable animation with `duration_ms: 0`.
    pub fn at(&self, elapsed_ms: f64) -> Result<Scene, SceneError> {
        let progress = eased_progress(&self.timing, elapsed_ms)?;
        self.frame_at(progress)
    }

    fn frame_at(&self, progress: f64) -> Result<Scene, SceneError> {
        let rows = interpolate_rows(
            &self.from.data.rows,
            &self.to.data.rows,
            progress,
            &self.baselines,
        )?;
        let data = Data { rows };
        let spec = if progress <= 0.0 {
            &self.from
        } else {
            &self.to
        };
        build_scene_with(spec, &data, &self.state, &self.view, &self.style)
    }
}

fn eased_progress(timing: &TransitionTiming, elapsed_ms: f64) -> Result<f64, SceneError> {
    if !elapsed_ms.is_finite() {
        return Err(transition_error(
            "elapsed_ms",
            "elapsed time must be finite",
        ));
    }
    Ok(
        if timing.duration_ms == 0.0 || elapsed_ms >= timing.duration_ms {
            1.0
        } else if elapsed_ms <= 0.0 {
            0.0
        } else {
            timing.easing.apply(elapsed_ms / timing.duration_ms)
        },
    )
}

fn validate_timing(timing: &TransitionTiming) -> Result<(), SceneError> {
    if !timing.duration_ms.is_finite() || timing.duration_ms < 0.0 {
        return Err(transition_error(
            "duration_ms",
            "transition duration must be finite and non-negative",
        ));
    }
    Ok(())
}

impl MorphTransition {
    /// Build a scene morph transition between two specs that may differ in non-data structure
    /// (for example mark, encoding, presentation). The two endpoint scenes must be morphable
    /// under [`Scene::morph`], which is checked here.
    pub fn new(
        from: Spec,
        to: Spec,
        view: View,
        style: Style,
        state: ReaderState,
        timing: TransitionTiming,
    ) -> Result<Self, SceneError> {
        validate_timing(&timing)?;
        let from_scene = build_scene_with(&from, &from.data, &state, &view, &style)?;
        let to_scene = build_scene_with(&to, &to.data, &state, &view, &style)?;
        from_scene.morph(&to_scene, 0.5)?;
        Ok(Self {
            from,
            to,
            view,
            style,
            state,
            timing,
        })
    }

    /// Build the frame for an elapsed time in milliseconds. Values outside the duration clamp
    /// to the exact endpoint scenes; a zero duration always returns the target frame.
    pub fn at(&self, elapsed_ms: f64) -> Result<Scene, SceneError> {
        let progress = eased_progress(&self.timing, elapsed_ms)?;
        let from_scene = build_scene_with(
            &self.from,
            &self.from.data,
            &self.state,
            &self.view,
            &self.style,
        )?;
        let to_scene = build_scene_with(
            &self.to,
            &self.to.data,
            &self.state,
            &self.view,
            &self.style,
        )?;
        if progress <= 0.0 {
            Ok(from_scene)
        } else if progress >= 1.0 {
            Ok(to_scene)
        } else {
            from_scene.morph(&to_scene, progress)
        }
    }
}
