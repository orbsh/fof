# 0070 — Mode aggregate and window op

Status: **Accepted** (2026-12-24).

## Context

`aggregate` and `window` supported statistical ops but no categorical mode (most frequent
value). M64 adds `mode` to the shared `AggregateKind` set. In `aggregate` it works on any
scalar datum and returns the original datum (so category modes stay strings); in `window` it
works on the numeric window values (window's existing numeric-input rule applies).

## Decision

- Spec (`spec.rs`): `AggregateKind::Mode` (JSON `"mode"`).
- Evaluation (`data.rs`):
  - `aggregate`: counts labels across group members and returns the original datum with the
    highest count; ties select the label that appears first in group member order;
  - `window`: counts numeric window values and returns the value with the highest count; ties
    select the earliest value in the window; result must be finite (existing check).
- Validation (`validate.rs`): `aggregate` requires the input field
  (`aggregate_field_required`) but not numeric input (like min/max/first/last/count_distinct);
  output profile is numeric when the input profile is numeric, otherwise `any` (so a
  categorical mode can feed band/color channels). `window` keeps the numeric requirement
  (`window_requires_numeric`) and numeric output profile.
- Wasm parity mounts a categorical aggregate mode spec (color band encoding) and a numeric
  trailing window mode spec on `#host6`, checking values (188 checks total).
- Native tests `tests/m64.rs` cover categorical and numeric aggregate modes with earliest-tie
  resolution, trailing window mode with ties, missing-field diagnostics, window numeric
  rejection and op JSON parsing (254 tests total).

## Consequences

- Most-common-category summaries and rolling modes are expressible with the existing
  transforms; tie-breaking is deterministic (first in group/window order).
- Workspace clippy, wasm32 clippy, wasm build and parity (188 checks) pass.
