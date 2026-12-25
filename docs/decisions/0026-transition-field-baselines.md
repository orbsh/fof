# 0026 — Per-field enter/exit baselines for transitions

Status: **Accepted** (2026-12-24).

## Context

ADR 0020 made entering rows grow numeric fields from zero and exiting rows shrink them to zero.
For position fields (a time value, an index, a category coordinate) zero is rarely the visual
edge of the chart, so hosts had to add separate display fields just to avoid flying in from zero.
M20 adds explicit per-field numeric baselines while keeping zero as the default.

## Decision

- `TransitionBaselines { enter: BTreeMap<String, f64>, exit: BTreeMap<String, f64> }` holds
  optional start/end values per numeric field. `Transition` carries `pub baselines` (default
  empty, set by `Transition::new`); `Transition::with_baselines(self, baselines)
  -> Result<Self, SceneError>` replaces them.
- Interpolation formulas become:
  - entering numeric field: `baseline + (target - baseline) * t` (default baseline `0.0`, which is
    the ADR 0020 formula);
  - exiting numeric field: `source + (baseline - source) * t` (default baseline `0.0`, which is
    the ADR 0020 formula).
  Non-numeric fields, row ordering, endpoint exactness, target-frame behaviour and the
  zero-duration rule are unchanged; at `t = 1` exiting rows are still absent.
- Validation (errors at `transition.baselines`): every baseline value must be finite; every
  baseline field must be present and numeric in every entering row (for `enter`) or exiting row
  (for `exit`) of the transition. If there are no entering/exiting rows respectively, only
  finiteness is checked, so a host may preconfigure baselines for later frames.
- wasm `transition_start` payload gains optional `baselines`:
  `{ enter?: { field: number }, exit?: { field: number } }` with strict unknown-key refusal.
  It is applied through `Transition::with_baselines` before the progress-0 frame is built and
  painted; validation errors throw and leave the context and any active transition untouched. The
  JS timer wrapper passes the payload through unchanged.

## Consequences

- Entering/exiting position fields can start or end at a host-chosen baseline (for example an
  axis edge or a previous value) without adding synthetic columns; omitted fields keep the
  zero-baseline ADR 0020 behaviour.
- `tests/m20.rs` covers entering and exiting baselines, defaults, target disappearance and all
  validation errors; the parity page adds baseline start-frame, cancel, default-zero and
  invalid-baseline checks (69 checks total; 110 native tests total).
- Geometry path morphing landed as a primitive in M25 (ADR 0031); cross-mark scene morphing
  landed in M26 (ADR 0032); `MorphTransition` landed in M27 (ADR 0033); a timeout/force-finish
  convenience remains open; time-string interpolation landed in M22 (ADR 0028); automatic
  baseline inference from geometry landed in M24 (ADR 0030); the fluxen wasm build step landed
  in M28 (ADR 0034).
