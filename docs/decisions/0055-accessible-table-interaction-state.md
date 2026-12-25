# 0055 — Accessible table interaction state

Status: **Accepted** (2026-12-24).

## Context

`Scene::accessible_table()` (M36, ADR 0042) exposed visible rows and a structural summary, but
not the reader's active interaction state. Screen readers and in-page agents reading the table
could not tell which rows are selected, hovered or keyboard-focused, or which series are hidden.

## Decision

- `AccessibleTable` (`access.rs`) gains additive fields, all `#[serde(default)]` so legacy JSON
  still deserializes:
  - `selected_row_ids: Vec<String>` — effective selection from `Controls.selection` (pruned,
    deduplicated, selection order);
  - `hovered_row_id: Option<String>` — effective hovered row id;
  - `focused_row_id: Option<String>` — effective keyboard-focused row id;
  - `hidden_series: Vec<String>` — series labels hidden by the reader in legend order.
  Columns, rows, row ids and summary stay unchanged.
- wasm `accessible_table(ctx)` serializes the same struct, so the attributes cross to browsers
  without a separate mapping.
- Parity adds checks on the focus scene (focused id present then cleared after Escape) and on
  the legend scene (hidden series after legend click) (153 checks total).
- Native tests `tests/m49.rs` cover state exposure plus JSON fields, pruning to effective
  controls, empty defaults and legacy JSON deserialization (208 tests total).

## Consequences

- Accessible table consumers get both the data table and the current reader interaction state
  from one readout; hosts can announce focus/selection changes by re-reading `accessible_table`.
- Workspace clippy, wasm32 clippy, wasm build and parity (153 checks) pass.
