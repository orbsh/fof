# 0023 — Multi-field linkage slots as key tuples

Status: **Accepted** (2026-12-24).

## Context

M13 settled the linkage slot as a single field plus distinct values; matching different chart
fields or combinations required either a host-side rewrite or was impossible. M17 generalises the
slot to several fields kept as whole key tuples, so linkage can join on composite keys
(for example country + year) without creating false matches from per-field cross products.

## Decision

- `LinkSlot` becomes `{ fields: Vec<String>, tuples: Vec<Vec<Datum>> }`. A target row matches
  when every slot field equals the corresponding value of one tuple; tuples are not combined
  across fields. `LinkSlot::single(field, values)` remains as a convenience constructor for
  one-field slots.
- `link_slot_from_selection(scene, state, fields: &[String])`:
  - validates the field list first: non-empty and unique (`link.fields`);
  - walks visible scene rows in order, keeps selected rows, collects distinct tuples of the
    listed fields in first-appearance order (`link.field` when a selected row lacks a field);
  - returns `None` when nothing is selected.
- `linked_rows(scene, slot)` validates the slot (fields non-empty/unique at `link.fields`, every
  tuple length equal to the field count at `link.tuples`), returns matching row ids in scene
  order, and refuses a missing target field at `link.field`. An empty tuple list yields no rows.
- `state_with_link` is unchanged: selection is replaced by linked rows (empty for `None`), brush
  cleared, other state preserved, no events.
- wasm binding (supersedes the single-field JS shape of M15):
  - `link_slot(id, fields)` accepts either one JS string or an array of field-name strings and
    returns `{ fields, tuples }` or `null`;
  - `link_rows(id, slot)` and `apply_link(id, slot | null)` consume the same tuple shape; slot
    values remain strict JSON scalars.
- Parity page updates its linkage checks to the new shape and adds a multi-field case
  (`["month", "sales"]`) proving that a composite tuple does not match a chart with the same
  month but a different sales value.

## Consequences

- Multi-field joins work through the same local-slot flow as single-field linkage; tuple
  semantics avoid Cartesian false positives, and the wasm/JS surface carries the canonical
  `{ fields, tuples }` shape.
- Remote/persistent tokens landed in M19 (ADR 0025); network transport, a JS timer wrapper (landed
  M18, ADR 0024), the acc direct text bridge and the fluxen wasm build step remain open.
