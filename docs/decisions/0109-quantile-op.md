# 0109 — Quantile aggregate and window op

Status: **Accepted** (2026-12-26).

## Context

`median` covers only the 50% point and `mode` only the most frequent value; percentiles such as
P25/P75 for outlier envelopes or SLO latencies need an arbitrary level. M103 adds a `quantile`
aggregate/window op with an explicit `q` parameter.

## Decision

- Spec (`spec.rs`): `AggregateKind::Quantile`; `q: Option<f64>` on both `AggregateOp` and
  `Transform::Window` (JSON `"q"`, omitted when absent). Absent `q` defaults to `0.5`.
- Evaluation (`data.rs`): sort the numeric input values ascending; `position = q * (n - 1)`,
  linearly interpolate between the floor/ceil neighbours; empty input yields `0.0`; a single value
  returns itself. Aggregate groups and trailing/leading/centered window slices share the same
  helper.
- Validation (`validate.rs`): quantile is a numeric-input op like sum/mean/median; new
  `invalid_quantile_q` rejects non-finite or out-of-range `[0, 1]` q on both aggregate and window
  paths; new `unexpected_quantile_q` rejects `q` on a non-quantile op or non-quantile window;
  output profile is numeric.
- Tests/parity: `tests/m103.rs` covers aggregate quantile interpolation/grouping, window trailing
  quantiles, JSON q serialization and all three validation diagnostics; parity adds a quantile
  aggregate snapshot and invalid-q diagnostic (264 checks total, 364 native tests).

## Consequences

- P25/P75 and other percentiles can be declared directly in aggregate and rolling-window
  pipelines without hand-written `fold`/`window` workarounds.
- Existing aggregate/window JSON without `q` stays byte-identical.
