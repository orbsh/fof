# 0060 — Median aggregate and window op

Status: **Accepted** (2026-12-24).

## Context

`aggregate` and `window` share `AggregateKind`, which offered `count`, `sum`, `mean`, `min` and
`max`. Median summaries (robust to outliers) were not expressible in either transform. M54 adds
`median` to the shared op set.

## Decision

- Spec (`spec.rs`): `AggregateKind::Median` added alongside the existing five op kinds.
- Evaluation (`data.rs`):
  - `aggregate` median collects numeric member values and sorts with `total_cmp`; odd counts
    return the middle value, even counts return the mean of the two middle values, empty groups
    return `0.0` (same empty-group convention as mean);
  - `window` median sorts the trailing window values and applies the same odd/even rule; results
    must be finite (existing window check).
- Validation (`validate.rs`): `median` requires numeric input in `aggregate`
  (`aggregate_requires_numeric`, `.ops[i].field`) like `sum`/`mean`, and produces a numeric
  profile; `window` already requires numeric input for every op (`window_requires_numeric`).
- Wasm parity mounts an aggregate-median bar spec and a window-median line spec on `#host6`,
  checking the resulting row fields (165 checks total).
- Native tests `tests/m54.rs` cover odd/even/single-group aggregate medians, trailing per-row
  window medians with source preservation, non-numeric diagnostics for both transforms, and
  aggregate op JSON round-trip (225 tests total).

## Consequences

- Median is available everywhere `AggregateKind` is accepted without new transform types; no
  schema field is added beyond the op output.
- Workspace clippy, wasm32 clippy, wasm build and parity (165 checks) pass.
