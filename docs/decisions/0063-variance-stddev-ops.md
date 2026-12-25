# 0063 — Variance and std_dev aggregate and window ops

Status: **Accepted** (2026-12-24).

## Context

`aggregate` and `window` supported count/sum/mean/median/min/max/first/last but not spread
measures. M57 adds `variance` and `std_dev` to the shared `AggregateKind` set, using the
population denominator (divide by `n`), so no sample-size adjustment is implicit.

## Decision

- Spec (`spec.rs`): `AggregateKind::Variance` and `AggregateKind::StdDev`; serde snake_case
  serializes them as `"variance"` and `"std_dev"`.
- Evaluation (`data.rs`):
  - helper `variance_values(values)`: empty -> `0.0`; otherwise population variance
    `sum((x - mean)^2) / n`; `std_dev` is `sqrt(variance)`;
  - `aggregate`: collects numeric member values (same convention as mean/median) and writes the
    variance or std_dev datum;
  - `window`: collects trailing window values and applies the same helper; existing finite-result
    check applies.
- Validation (`validate.rs`): both ops require numeric input in `aggregate`
  (`aggregate_requires_numeric`, `.ops[i].field`) like sum/mean/median and produce numeric
  profiles; `window` keeps its numeric input requirement for every op.
- Wasm parity mounts an aggregate variance/std_dev bar spec and a window variance/std_dev line
  spec on `#host6`, checking snapshot values (171 checks total).
- Native tests `tests/m57.rs` cover a population variance/std_dev example (`[2,4,4,4,5,5,7,9]`
  -> variance 4, std_dev 2), trailing window variance/std_dev, non-numeric diagnostics for both
  transforms, and op JSON names (234 tests total).

## Consequences

- Spread summaries are available in both transforms without new transform types; the population
  denominator is documented and tested.
- Workspace clippy, wasm32 clippy, wasm build and parity (171 checks) pass.
