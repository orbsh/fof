# 0071 — Select data transform

Status: **Accepted** (2026-12-24).

## Context

After joining or carrying source rows with many columns, specs often need only a subset for
drawing and accessible table output. M65 adds `select`, the field-projection counterpart to
`rename`: `{ "type": "select", "fields": ["month", "sales"] }`.

## Decision

- Spec (`spec.rs`): `Transform::Select { fields: Vec<String> }`.
- Evaluation (`data.rs`): in transform order, each row's field map is replaced with only the
  listed fields (removed fields disappear from scene rows and accessible table columns); row
  ids, row order and row count are unchanged. Empty field lists, duplicate field names and a
  selected field missing from a row are runtime render errors; validation reports them first.
- Validation (`validate.rs`): new codes `empty_select_fields` (`fields`) and
  `duplicate_select_field` (`fields[i]`); unknown fields use existing field checks on
  `fields[i]`; the output schema becomes exactly the selected field profiles, so later
  transforms/encodings/scale checks only see retained fields.
- Wasm parity mounts a select bar spec on `#host6`, checking dropped fields, retained values
  and accessible table columns (190 checks total).
- Native tests `tests/m65.rs` cover field retention/row identity and JSON round-trip, schema
  propagation into a following `aggregate`, and empty/duplicate/unknown diagnostics (257 tests
  total).

## Consequences

- Specs can project rows to the needed field vocabulary before transforms and encodings;
  dropped fields no longer appear in rows or the accessible table.
- Workspace clippy, wasm32 clippy, wasm build and parity (190 checks) pass.
