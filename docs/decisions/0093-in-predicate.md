# 0093 — In filter predicate

Status: **Accepted** (2026-12-24).

## Context

Filtering a categorical field to a small set of values required chaining `or` clauses of
`compare`. M87 adds `{"op":"in","field":"region","values":["east","north"]}`.

## Decision

- Spec (`spec.rs`): `Predicate::In { field, values }` where `values` is a scalar array
  (schema attribute maps it to `Vec<serde_json::Value>`); `op` is `"in"`.
- Evaluation (`data.rs`): rows with a present field whose `Datum` equals (via `cmp_total`) any
  converted listed value match; missing fields do not match; combine with `and`/`or`/`not`.
- Validation (`validate.rs`): field checked with `require_field` at `.field`; empty arrays emit
  new `empty_predicate_values` at `.values`; non-scalar/null entries emit `literal_not_scalar`,
  non-finite floats `non_finite_number` at `.values[i]`.
- Wasm parity filters a four-row spec on `#host6` with `in` over `["east","north"]` checking ids
  (`a,c,d`) and an empty-values validation diagnostic (236 checks total).
- Native tests `tests/m87.rs` cover string/numeric membership, JSON round-trip and `not`/`and`
  composition, and empty/null/unknown-field diagnostics (322 tests total).

## Consequences

- Specs can express set-membership filters directly with one predicate and clear diagnostics.
- Workspace clippy, wasm32 clippy, wasm build and parity (236 checks) pass.
