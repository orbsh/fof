# 0094 — Like wildcard filter predicate

Status: **Accepted** (2026-12-24).

## Context

Text filtering by prefix/contains required exact `in` lists or `compare` equality. M88 adds
`{"op":"like","field":"name","pattern":"a*"}` with wildcard string matching.

## Decision

- Spec (`spec.rs`): `Predicate::Like { field, pattern }` with `op` `"like"`.
- Evaluation (`data.rs`): string fields match an anchored pattern where `*` matches any run
  (including empty) and `?` matches one character; matching is unicode-scalar based, case
  sensitive and treats other characters (`.`, `[`, `]`, etc.) literally; non-string or missing
  fields do not match.
- Validation (`validate.rs`): field checked with `require_field` at `.field`; pattern is any
  string (empty pattern matches only empty strings).
- Wasm parity filters four-row data on `#host6` with `a*` (ids `a,b`) and `*an*` (id `c`) on
  `#host6` (238 checks total).
- Native tests `tests/m88.rs` cover anchored prefix/suffix/single-character/exact patterns,
  literal regex characters, non-string exclusion, empty pattern, JSON round-trip and unknown
  field diagnostics (325 tests total).

## Consequences

- Specs can express prefix/contains-style text filters without enumerating values; `like` does
  not interpret regular expressions.
- Workspace clippy, wasm32 clippy, wasm build and parity (238 checks) pass.
