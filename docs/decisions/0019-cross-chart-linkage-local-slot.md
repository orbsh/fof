# 0019 — Cross-chart linkage through a local slot

Status: **Accepted** (2026-12-24).

## Context

ADR 0004/0010 left the cross-chart linkage channel open: server round-trip versus a local slot.
M13 settles it as a local value slot managed by the host, expressed as pure functions in the
core, with no network, no host-global state and no grammar extension.

## Decision

- The channel is a host-owned `LinkSlot` value:
  ```text
  LinkSlot { field: String, values: Vec<Datum> }
  ```
  `values` are distinct scalar values in source row order. It is an ordinary in-memory value;
  no carrier or server transport is introduced in this revision.
- `link_slot_from_selection(scene, state, field) -> Result<Option<LinkSlot>, SceneError>`:
  - walks the scene's visible evaluated rows in row order, keeps rows whose id is in
    `state.selection` (brush selections are already in the selection), and collects distinct
    values of `field` in first-appearance order;
  - returns `None` when nothing is selected;
  - a selected row without the field is refused at `link.field`.
- `linked_rows(scene, slot) -> Result<Vec<String>, SceneError>`:
  - returns the ids of scene rows whose `slot.field` value equals one of `slot.values`, in scene
    row order;
  - an empty value list yields no rows; a scene without the field is refused at `link.field`.
- `state_with_link(scene, state, slot: Option<&LinkSlot>) -> Result<ReaderState, SceneError>`:
  - clones the target state, replaces `selection` with the linked rows (empty when the slot is
    `None`), and clears `brush`; hover, hidden series, overrides, coordinate/mark/stack choices
    are preserved;
  - emits no events, so applying linkage cannot feed back into the source chart.
- Comparisons use scalar `Datum` equality (numbers as `f64`, strings exact, booleans, null);
  a host linking differently named target fields constructs a `LinkSlot` with the target field
  and the source values.
- Resolution: the linkage channel is the **local slot**, not server round-trip. The host flow is:
  handle source events -> derive `LinkSlot` from the new source state -> store it in the local
  slot -> call `state_with_link` on peer charts -> rebuild their scenes. Clearing the source
  selection yields `None`, which clears linked selections on peers.

## Consequences

- Linkage is testable and replayable without sockets, and one pure chain covers selection and
  brush (brush rows become selection values).
- Cross-chart linkage is single-field and selection-based; multi-field linkage, independent local
  selection on target charts, remote/persistent slots remain open (the wasm JS binding for the
  slot landed in M15, ADR 0021). Row insertion/removal transitions landed in M14 (ADR 0020); the
  acc direct text bridge remains open.
