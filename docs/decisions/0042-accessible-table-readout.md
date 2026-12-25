# 0042 — Accessible data table readout

Status: **Accepted** (2026-12-24).

## Context

M34 added keyboard focus and activation, but the engine still had no plain tabular readout of
the data a figure draws for screen readers, hosts and LLM consumers. The scene already carries
the visible evaluated rows, legend and effective encoding; M36 derives a deterministic accessible
table and a short structural summary from them.

## Decision

- Core (`access.rs`): `AccessibleTable { columns, rows, row_ids, summary }` (`Serialize`,
  `Deserialize`) and `Scene::accessible_table(&self) -> AccessibleTable`:
  - `columns`: `"id"` first, then the declared series field (if any, unless it is `"id"`), then
    all remaining row field names sorted lexicographically;
  - `rows`: visible `scene.rows` in scene order, values aligned to `columns`; the `id` column is
    `row.id`, other values use `Datum::label()` (plain strings like `"10"`), absent fields are
    empty strings;
  - `row_ids`: visible row ids in scene order (parallel to `rows`);
  - `summary`: deterministic English sentence of the structural facts only — `"<mark> chart in
    <coordinate> coordinates: <n> rows"`, optional `" (<h> hidden)"` when rows belong to hidden
    series, optional `"; series: a, b"` from `Controls.legend`, and `"; x=field, y=field,
    color=field, ..."` from effective encoding channels in `x,y,color,size,shape,text` order.
    No titles, locale formatting or prose inference beyond these facts.
- Wasm (`fof-wasm`): `accessible_table(ctx) -> { columns, rows, row_ids, summary }` (same shape
  via `serde_json::to_value`); unknown context rejects.
- Parity adds accessible-table core and unknown-context checks (120 checks total).

## Consequences

- Screen readers, hosts and agents can read the drawn rows and structure as a simple table
  without pixels; hidden series are excluded from rows and counted in the summary.
- Native tests `tests/m36.rs` cover series line columns/rows/summary, hidden-series omission and
  summary counts, non-series bar ordering and JSON serialization (164 tests total); workspace
  clippy, wasm32 clippy, wasm build and parity (120 checks) pass.
