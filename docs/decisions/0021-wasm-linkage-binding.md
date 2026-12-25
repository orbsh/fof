# 0021 — wasm linkage binding for the local slot

Status: **Accepted** (2026-12-24).

## Context

M13 settled cross-chart linkage as a local `LinkSlot` value and exported pure core helpers, but
the browser carrier (`fof-wasm`) had no JS surface for the slot, so fluxen-side hosts could not
drive linkage without reimplementing scalar conversion and state application themselves.

## Decision

The wasm carrier exports three functions over the local slot contract:

- `link_slot(id, fields) -> { fields, tuples } | null`: derives the source slot from the context's
  current selection (`state.selection`, brush rows included) for one field name or an array of
  field names (M17, ADR 0023 replaces the single-field `{ field, values }` shape); returns `null`
  when nothing is selected; scalar values are emitted as JSON scalars.
- `link_rows(id, slot) -> [rowId]`: returns matching row ids in scene order; a `null` slot yields
  an empty array.
- `apply_link(id, slot)`: projects the slot onto the context's state via `state_with_link`
  (selection replaced, brush cleared, other state preserved), rebuilds and repaints atomically
  from a cloned document; a `null` slot clears the linked selection. It emits no events, so linked
  contexts cannot feed back into the source.

Slot parsing is strict: `{ field: string, values: [scalar] }` with no unknown keys; values may be
JSON null, boolean, finite number or string, and non-scalar values are refused. Context ids stay
the existing `mount` handle; unknown ids throw the same `fof: unknown context <id>` error as the
other exports.

The browser parity page (`crates/fof-wasm/test/parity.html`) adds a third host with a linkage
target: it selects a source row, derives the slot, checks `link_rows`, applies the slot, verifies
the projected selection through `link_slot`, clears with `null`, and confirms no events were sent
by linkage.

## Consequences

- A host can keep one `LinkSlot` JS object in memory, derive it with `link_slot` after source
  events, and push it to peer contexts with `apply_link`; no server round-trip or duplicate scalar
  conversion is needed.
- Multi-field tuple slots landed in M17 (ADR 0023); persistent tokens landed in M19 (ADR 0025),
  with network transport left to the host. The acc direct text bridge remains open; the fluxen
  container build step for wasm artifacts still waits for FoF publication. The transition binding
  landed in M16 (ADR 0022).
