# 0076 — Dedupe data transform

Status: **Accepted** (2026-12-24).

## Context

Row tables can contain duplicate keys after joins or unions; chart specs need one row per key
tuple without writing custom filters. M70 adds `dedupe`,
`{ "type": "dedupe", "fields": ["month", "region"] }`, keeping the first row for each distinct
tuple of the listed fields in current row order.

## Decision

- Spec (`spec.rs`): `Transform::Dedupe { fields: Vec<String> }`.
- Evaluation (`data.rs`): in transform order, rows are scanned in current order and the first
  row for each tuple of field labels (via `Datum::label`) is kept; later rows with the same
  tuple are dropped. Kept rows preserve ids/fields/order; empty lists, duplicate field names
  and missing fields are runtime render errors (validation reports them first).
- Validation (`validate.rs`): new codes `empty_dedupe_fields` (`fields`) and
  `duplicate_dedupe_field` (`fields[i]`); unknown fields use existing `unknown_field` checks on
  `fields[i]`; row schema is unchanged.
- Wasm parity mounts a dedupe bar spec on `#host6` checking retained ids/values (`a,b,d`) and
  a duplicate-field `validate` diagnostic `duplicate_dedupe_field` (202 checks total).
- Native tests `tests/m70.rs` cover tuple dedupe with first-row retention and JSON round-trip,
  dedupe after `rename` (schema propagation), and empty/duplicate/unknown diagnostics (271
  tests total).

## Consequences

- Duplicate key rows can be removed declaratively before later transforms/encodings; row count
  changes as rows are dropped.
- Workspace clippy, wasm32 clippy, wasm build and parity (202 checks) pass.
