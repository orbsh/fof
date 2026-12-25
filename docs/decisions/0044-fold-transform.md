# 0044 — Fold data transform

Status: **Accepted** (2026-12-24).

## Context

ADR 0003 left `fold` as a later transform. Wide tables (one column per period) need a
wide-to-long step before encoding long-form channels. M38 adds `fold` to the closed transform
set: `{ "type": "fold", "fields": [...], "key": "...", "value": "..." }`.

## Decision

- Spec (`spec.rs`): `Transform::Fold { fields: Vec<String>, key: String, value: String }`;
  JSON shape `{"type":"fold","fields":["jan","feb"],"key":"month","value":"sales"}`.
- Evaluation (`data.rs`): in transform order, for each input row and each field in `fields`
  (field order, row order outer), emit one output row:
  - fields = all original fields except the folded `fields`, plus `key` = `Datum::Str(original
    field name)` and `value` = the original field's datum;
  - id = `"{original_id}:{field}"` so rows stay addressable in selection/state;
  - row count becomes `rows * fields.len()`; empty `fields` is refused.
- Validation (`validate.rs`): new codes `empty_fold_fields` (`fields`), `duplicate_fold_field`
  (`fields[i]`), `empty_fold_output` (`key`/`value`), `fold_output_collision` (`key`/`value`
  when `key == value` or the name collides with a field surviving after folding); folded field
  names are removed before output fields are inserted, so `key`/`value` may reuse a folded field
  name. Existing field diagnostics cover unknown/missing folded fields. The schema drops folded
  fields, adds `key` as non-numeric and `value` as the combined profile of the folded fields
  (numeric when all folded fields are numeric), so following `aggregate`/`bin` and encoding
  validate against the long-form fields.
- Wasm parity mounts a fold spec on `#host6`, checking the scene snapshot rows/ids/marks and
  accessible table shape (124 checks total).

## Consequences

- Wide tables can be reshaped in the grammar (`fold` then encode/aggregate/bin) without
  inventing per-column fields or chart presets.
- Native tests `tests/m38.rs` cover rows/fields/id order and preserved dimensions, JSON round-trip,
  `fold` feeding numeric aggregate sum, numeric/mixed value profiles through `bin` and scale
  validation, folded-name reuse, and validation diagnostics (172 tests total); workspace clippy,
  wasm32 clippy, wasm build and parity (124 checks) pass.
