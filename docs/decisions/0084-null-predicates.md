# 0084 — Null filter predicates

Status: **Accepted** (2026-12-24).

## Context

`fill` and `drop_null` addressed nullable fields, but `filter`'s `compare` predicate treats
missing fields as non-matching and cannot ask whether a field is null/missing. M78 adds
`is_null` and `not_null` predicates.

## Decision

- Spec (`spec.rs`): `Predicate::IsNull { field }` and `Predicate::NotNull { field }`, JSON
  `{"op":"is_null","field":"sales"}` / `{"op":"not_null","field":"sales"}`; compose with
  `and`/`or`/`not`.
- Evaluation (`data.rs`): `is_null` matches rows where the field is absent or `Datum::Null`;
  `not_null` is its complement (present and non-null). Row ids/order/fields are unchanged.
- Validation (`validate.rs`): empty field names use `empty_field_name`, unknown fields
  `unknown_field` on `.field`; the field is allowed to be nullable/missing in some rows
  (unlike `compare`'s `require_field`).
- Wasm parity filters a four-row spec with null/missing rows on `#host6` checking retained ids
  for `is_null` (`b,c`) and `not_null` (`a,d`) (218 checks total).
- Native tests `tests/m78.rs` cover both predicate filters, JSON round-trip and `or` composition
  with `compare`, and unknown/empty field diagnostics (295 tests total).

## Consequences

- Specs can route incomplete rows (for example to a placeholder table or a fill/replace chain)
  without changing data fields; nullable fields are queryable.
- Workspace clippy, wasm32 clippy, wasm build and parity (218 checks) pass.
