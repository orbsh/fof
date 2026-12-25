# 0096 — Between numeric range filter predicate

Status: **Accepted** (2026-12-24).

## Context

Numeric range filtering required chaining `compare` clauses with `and`. M90 adds
`{"op":"between","field":"sales","low":10,"high":20}` with an inclusive numeric range.

## Decision

- Spec (`spec.rs`): `Predicate::Between { field, low, high }` with `op` `"between"`; bounds are
  finite numbers.
- Evaluation (`data.rs`): numeric fields match when `low <= value <= high` (both endpoints
  inclusive); non-numeric or missing fields do not match.
- Validation (`validate.rs`): field checked with `require_field` at `.field`; non-numeric
  profiles emit new `between_requires_numeric` at `.field`; non-finite bounds or `low > high`
  emit new `invalid_between_range` at the predicate path.
- Wasm parity filters four-row numeric data on `#host6` with `between 10..20` checking ids
  (`b,c`) and a reversed-range validation diagnostic (242 checks total).
- Native tests `tests/m90.rs` cover inclusive boundaries, exact low==high, empty ranges, JSON
  round-trip with float bound, `and`/`not` composition, and reversed/non-numeric/unknown-field
  diagnostics (331 tests total).

## Consequences

- Specs can express numeric interval filters directly with inclusive semantics.
- Workspace clippy, wasm32 clippy, wasm build and parity (242 checks) pass.
