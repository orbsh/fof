# 0064 — Count distinct aggregate and window op

Status: **Accepted** (2026-12-24).

## Context

`aggregate` and `window` had no cardinality op: counting rows (`count`) is not the same as
counting distinct categories in a group or trailing window. M58 adds `count_distinct` to the
shared `AggregateKind` set. It counts distinct scalar labels (using the existing datum label
representation), so it accepts non-numeric input; this is the one op that relaxes the window
numeric-input rule.

## Decision

- Spec (`spec.rs`): `AggregateKind::CountDistinct` (JSON `"count_distinct"`).
- Evaluation (`data.rs`):
  - `aggregate`: collects labels of the input field across group members into a sorted set and
    writes the set size as a number; field is required;
  - `window`: when the op is `count_distinct`, each trailing window collects member labels into a
    set and writes its size; non-numeric fields are accepted for this op only. Other window ops
    keep the numeric requirement and finite-result check.
- Validation (`validate.rs`):
  - `aggregate`: field is required (`aggregate_field_required`); numeric requirement does not
    apply (like min/max/first/last); output profile is numeric;
  - `window`: `window_requires_numeric` is skipped only for `count_distinct`; output profile is
    numeric.
  - `aggregate_requires_numeric` / `window_requires_numeric` diagnostics now enumerate
    sum/mean/median/variance/std_dev (and all ops except count_distinct for window) as before.
- Wasm parity mounts an aggregate count_distinct bar spec and a window count_distinct line spec
  on `#host6`, checking snapshot values (173 checks total).
- Native tests `tests/m58.rs` cover unique categorical/numeric labels per group, trailing
  window distinct counts with source preservation, missing-field diagnostics, window_sum
  numeric rejection and acceptance of count_distinct on text (237 tests total).

## Consequences

- Category cardinality (e.g. distinct regions per month) is expressible in both transforms with
  numeric output suitable for linear y encodings; no schema type changes.
- Workspace clippy, wasm32 clippy, wasm build and parity (173 checks) pass.
