# 0106 — Exp transform

Status: **Accepted** (2026-12-25).

## Context

M99 added the natural-logarithm `log` transform for skew-corrected chart data. The inverse
operation is equally useful when a derived column is stored on a log scale and needs to be drawn
or exported in original units. M100 adds the natural-exponential `exp` transform.

## Decision

- Spec (`spec.rs`): `Transform::Exp { field, output }`, JSON `{"type":"exp","field":"value",
  "as":"expanded"}`; `as == field` replaces in place.
- Evaluation (`data.rs`): each row's field must be a finite number; the value is replaced with
  `exp(value)`, which must be finite (overflow rejects); ids, row order and row count stay
  unchanged; results are computed from original values before writing back.
- Validation (`validate.rs`): field checked with `require_field`; non-numeric profiles emit new
  `exp_requires_numeric` at `.field`; empty output emits new `empty_exp_output` at `.as`; a
  non-in-place colliding output emits new `duplicate_exp_output` at `.as`; output profile is
  numeric.
- Wasm parity mounts a three-row line spec on `#host6` with `exp` in place checking values
  `1, 2, e` within tolerance and a non-numeric validation diagnostic (260 checks total).
- Native tests `tests/m100.rs` cover in-place exponential, separate output preserving the source
  field, JSON round-trip, and non-numeric/empty/collision diagnostics (358 tests total).

## Consequences

- Specs can round-trip log-scaled columns to original units through the transform pipeline.
- Workspace clippy, wasm32 clippy, wasm build and parity (260 checks) pass.
