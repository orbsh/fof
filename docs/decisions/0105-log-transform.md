# 0105 — Log transform

Status: **Accepted** (2026-12-25).

## Context

Skewed positive data is often plotted after a logarithm, but FoF's `log` scale maps positions
only — it does not create a derived column for color/area encodings, labels or table exports.
M99 adds a `log` data transform computing the natural logarithm of a positive numeric field.

## Decision

- Spec (`spec.rs`): `Transform::Log { field, output }`, JSON `{"type":"log","field":"sales",
  "as":"logged"}`; `as == field` replaces in place.
- Evaluation (`data.rs`): each row's field must be a finite number greater than zero; the value
  is replaced with `ln(value)`, which must be finite; ids, row order and row count stay
  unchanged; results are computed from original values before writing back.
- Validation (`validate.rs`): field checked with `require_field`; non-numeric or non-positive
  profiles emit new `log_requires_positive` at `.field`; empty output emits new
  `empty_log_output` at `.as`; a non-in-place colliding output emits new `duplicate_log_output`
  at `.as`; output profile is numeric.
- Wasm parity mounts a three-row line spec on `#host6` with `log` in place checking values
  `0, ln2, 2 ln2` within tolerance and a non-positive validation diagnostic (258 checks total).
- Native tests `tests/m99.rs` cover in-place natural logarithm, separate output preserving the
  source field, JSON round-trip, and non-positive/non-numeric/empty/collision diagnostics
  (355 tests total).

## Consequences

- Specs can derive log-transformed columns for any channel or export without changing scales.
- Workspace clippy, wasm32 clippy, wasm build and parity (258 checks) pass.
