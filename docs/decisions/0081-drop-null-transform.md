# 0081 — Drop-null data transform

Status: **Accepted** (2026-12-24).

## Context

`fill` (M73) resolves nullable numeric fields; the complementary operation is removing rows
whose key fields are missing or null before aggregation/encodings. M75 adds `drop_null`,
`{ "type": "drop_null", "fields": ["sales"] }`.

## Decision

- Spec (`spec.rs`): `Transform::DropNull { fields: Vec<String> }`.
- Evaluation (`data.rs`): rows are retained only when every listed field is present and not
  `Datum::Null`; row ids, fields and order of retained rows are preserved, row count may shrink.
  Empty lists, duplicate names and missing fields are runtime render errors (validation reports
  them first).
- Validation (`validate.rs`): new codes `empty_drop_null_fields` (`fields`) and
  `duplicate_drop_null_field` (`fields[i]`); empty names use `empty_field_name`, unknown fields
  use `unknown_field` on `fields[i]`. Listed fields are allowed to have nulls/missing rows
  before the transform; after it their schema profiles are marked complete (`present == total`,
  `nulls == 0`) so later encodings/transforms see them as resolved.
- Wasm parity mounts a drop_null bar spec with null/missing rows on `#host6` checking retained
  ids/values (`a,d` / `10,20`) and a duplicate-field validation diagnostic (212 checks total).
- Native tests `tests/m75.rs` cover null/missing row dropping and JSON round-trip, later
  aggregate/encoding validation after drop_null, and empty/duplicate/unknown diagnostics (286
  tests total).

## Consequences

- Specs can drop incomplete key rows declaratively before transforms or encodings; schema
  validation follows the transform's completion guarantee.
- Workspace clippy, wasm32 clippy, wasm build and parity (212 checks) pass.
