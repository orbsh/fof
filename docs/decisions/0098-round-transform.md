# 0098 — Round numeric transform

Status: **Accepted** (2026-12-25).

## Context

Charts built from computed or statistically transformed data often need a fixed number of
decimal digits for labels, tables and stable presentation. M92 adds a `round` transform that
rounds a numeric field to a requested precision, either into a new field or in place.

## Decision

- Spec (`spec.rs`): `Transform::Round { field, digits, output }`, JSON
  `{"type":"round","field":"sales","digits":2,"as":"rounded"}`; `digits` is an unsigned
  integer capped at 12.
- Evaluation (`data.rs`): for each row the numeric field is scaled by `10^digits`, rounded with
  Rust `f64::round` and divided back; values whose scaled form would overflow are left unchanged
  (the rounded value at that precision is the value itself); the result must be finite. Updates
  are computed from the original rows before writing, so `as == field` works in place.
- Validation (`validate.rs`): field checked with `require_field` at `.field`; non-numeric
  profiles emit new `round_requires_numeric` at `.field`; `digits > 12` emits new
  `invalid_round_digits` at `.digits`; empty output emits new `empty_round_output` at `.as`; a
  non-in-place output colliding with an existing field emits new `duplicate_round_output` at
  `.as`; otherwise the output profile is numeric with the current total.
- Wasm parity mounts a three-row line spec on `#host6` checking rounded values
  (`1.23,2.35,3.46`) and an invalid-digits validation diagnostic (244 checks total).
- Native tests `tests/m92.rs` cover in-place rounding (`as == field`), separate output with
  source preservation, `digits = 0`, large values, JSON round-trip, and non-numeric/digits/empty/
  duplicate diagnostics (334 tests total).

## Consequences

- Specs can normalize displayed numeric precision with one deterministic transform.
- Workspace clippy, wasm32 clippy, wasm build and parity (244 checks) pass.
