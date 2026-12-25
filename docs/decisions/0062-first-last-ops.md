# 0062 — First/last aggregate and window ops

Status: **Accepted** (2026-12-24).

## Context

`aggregate` and `window` shared `AggregateKind` (`count`, `sum`, `mean`, `median`, `min`,
`max`) but could not pick the first or last value of a group/window. M56 adds `first` and `last`
to the shared op set.

## Decision

- Spec (`spec.rs`): `AggregateKind::First` and `AggregateKind::Last`.
- Evaluation (`data.rs`):
  - `aggregate` first/last return the first/last group member's field datum (any scalar type;
    missing input field is already a validation error); output profile stays numeric when the
    input profile is numeric, otherwise `any` (same as min/max);
  - `window` first/last return the first/last value of the trailing window (window input must
    be numeric, so results are numeric).
- Validation (`validate.rs`): first/last require an input field (`aggregate_field_required` when
  omitted, like sum/mean/median/min/max) and are not restricted to numeric input in `aggregate`;
  `window` keeps its numeric input requirement for every op.
- Wasm parity mounts an aggregate first/last bar spec and a two-window-op line spec on `#host6`,
  checking snapshot values (169 checks total).
- Native tests `tests/m56.rs` cover numeric and categorical aggregate first/last, trailing window
  first/last, missing-field diagnostics, numeric profile and op JSON round-trip (231 tests
  total).

## Consequences

- Group/window edge values (e.g. opening/closing prices per bucket) are expressible with the
  existing transforms; no new transform type is needed.
- Workspace clippy, wasm32 clippy, wasm build and parity (169 checks) pass.
