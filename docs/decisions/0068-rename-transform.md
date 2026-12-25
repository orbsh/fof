# 0068 — Rename data transform

Status: **Accepted** (2026-12-24).

## Context

Transforms can create fields (`bin`, `fold`, `aggregate`, `rank`, …) but there was no way to
rename an existing field before encoding. Hosts feeding differently-named source columns had
to duplicate them via another transform or rewrite the data table. M62 adds `rename` to the
closed transform set: `{ "type": "rename", "from": "sales", "to": "value" }`.

## Decision

- Spec (`spec.rs`): `Transform::Rename { from: String, to: String }`.
- Evaluation (`data.rs`): in transform order, each row moves the `from` datum to `to` (removing
  `from`); row ids, row order and row count are unchanged. `from == to` is allowed as a
  validated identity (source presence is still checked). Empty `to`, a `to` colliding with an
  existing field (when `to != from`) and a missing source field are runtime render errors;
  validation reports them first.
- Validation (`validate.rs`): source uses existing field checks (`unknown_field` on `from`);
  new codes `empty_rename_target` (`to`) and `duplicate_rename_target` (`to` when `to != from`
  collides with an existing field); on success the source profile is removed and inserted under
  `to`, so later transforms and encodings see the renamed field.
- Wasm parity mounts a rename bar spec on `#host6`, checking renamed values, absence of the old
  field and accessible table columns (184 checks total).
- Native tests `tests/m62.rs` cover value move/row-id preservation/new-field decoding, schema
  propagation into a subsequent `aggregate`, missing-source/empty-target/collision diagnostics
  and JSON round-trip (248 tests total).

## Consequences

- Field vocabulary can be normalized inside the transform pipeline without changing data rows
  or adding encoding aliases.
- Workspace clippy, wasm32 clippy, wasm build and parity (184 checks) pass.
