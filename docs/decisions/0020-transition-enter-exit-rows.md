# 0020 — Entering and exiting rows in transitions

Status: **Accepted** (2026-12-24).

## Context

ADR 0018 required identical row id sets in both transition frames, so data deltas that append
or remove rows could not animate. M14 extends the row interpolation contract to entering rows
(only in `to`) and exiting rows (only in `from`).

## Decision

- `Transition::new` no longer requires identical row id sets; row ids must still be unique in
  each frame (`transition.rows`). Rows present in both frames keep the ADR 0018 rules: same field
  keys and equal non-numeric values (`transition.fields`); numeric fields interpolate linearly.
- Entering rows (only in `to`):
  - numeric fields interpolate as `Value::Float(target * progress)` (grow from zero);
  - non-numeric fields keep the target value for the whole transition;
  - the row is present from progress 0 (at progress 0 its numeric fields are zero).
- Exiting rows (only in `from`):
  - numeric fields interpolate as `Value::Float(source * (1 - progress))` (shrink to zero);
  - non-numeric fields keep the source value for the whole transition;
  - the row is present while progress < 1 and is absent from the target frame.
- Output row order is deterministic: rows in `to` order (common plus entering), then exiting
  rows in `from` order for progress < 1.
- Endpoints: at progress 1 the frame is built from the target rows exactly (no exiting rows);
  at progress 0 common rows use the source fields exactly, exiting rows use source fields, and
  entering rows use their zero-numeric synthetic fields. When the row sets differ, the progress-0
  frame is therefore an enter/exit start view rather than a byte-for-byte rebuild of the `from`
  spec.
- Specs must still match except for `data.rows` (`transition.spec`), timing validation and the
  zero-duration target-frame rule are unchanged.

## Consequences

- Appends and removals animate with numeric fields opening/closing from zero; categories and
  labels of entering/exiting rows are visible for the whole transition.
- Caveats (explicit, not hidden): numeric position fields (for example a time value or an index)
  also start/end at zero unless a per-field baseline is supplied via `TransitionBaselines` /
  `Transition::with_baselines` (M20, ADR 0026) and a `DataDelta` wrapper via `Transition::from_delta`
  (M21, ADR 0027); ISO time-string interpolation landed in M22 (ADR 0028); automatic baseline
  inference from geometry landed in M24 (ADR 0030); geometry path morphing landed as a primitive
  in M25 (ADR 0031); cross-mark scene morphing landed in M26 (ADR 0032); the `MorphTransition`
  cross-spec wrapper landed in M27 (ADR 0033).
- Remaining open items overall: acc direct text bridge, wasm JS linkage binding (landed M15) and
  transition binding (landed M16), fluxen wasm build step (landed M28, ADR 0034).
