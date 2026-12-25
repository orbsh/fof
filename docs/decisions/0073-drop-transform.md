# 0073 — Drop data transform

Status: **Accepted** (2026-12-24).

## Context

M65 added `select` (keep only listed fields). The inverse operation is also useful when a
table has a few unwanted columns from a source join or fold: M67 adds `drop`,
`{ "type": "drop", "fields": ["note", "extra"] }`.

## Decision

- Spec (`spec.rs`): `Transform::Drop { fields: Vec<String> }`.
- Evaluation (`data.rs`): in transform order, each row removes the listed fields, preserving
  all remaining fields; row ids, row order and row count are unchanged. Empty lists, duplicate
  field names and missing fields are runtime render errors; validation reports them first.
- Validation (`validate.rs`): new codes `empty_drop_fields` (`fields`) and
  `duplicate_drop_field` (`fields[i]`); unknown fields use existing `unknown_field` checks on
  `fields[i]`; removed profiles leave the schema so later transforms, encodings and scale
  checks no longer see dropped fields.
- Wasm parity mounts a drop bar spec on `#host6`, checking removed fields, retained values and
  accessible table columns (195 checks total).
- Native tests `tests/m67.rs` cover field removal/row identity and JSON round-trip, schema
  propagation into a following `aggregate` plus unknown_field for encodings of dropped fields,
  and empty/duplicate/unknown diagnostics (262 tests total).

## Consequences

- Specs can prune unwanted columns without enumerating every retained field; dropped fields
  disappear from rows and the accessible table.
- Workspace clippy, wasm32 clippy, wasm build and parity (195 checks) pass.
