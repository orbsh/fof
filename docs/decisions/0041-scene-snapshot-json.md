# 0041 — Scene snapshot JSON export

Status: **Accepted** (2026-12-24).

## Context

The core `Scene` exposes every scale, axis, mark, element, control, readout and row in Rust, but
the wasm carrier exposed only pixels plus targeted queries (hit tests, tooltip, legend, etc.).
Agents, tests and hosts asking "what was drawn" from the browser side could not read the scene
as data. M35 adds a one-way JSON snapshot of the whole scene in core and wasm.

## Decision

- Serialization (`scene.rs`, `data.rs`):
  - `Datum` implements `Serialize` as plain JSON scalars (null/bool/number/string), so scene
    rows carry `fields` as ordinary JSON values rather than tagged variants; `DataRow` derives
    `Serialize`.
  - Scene/introspection types derive `Serialize`: `Element`, `Geometry` (internally tagged
    `type`, snake_case variants, e.g. `{ "type": "polyline", "points": [...] }`), `Domain`
    (externally tagged snake_case, e.g. `{ "discrete": ["Jan","Feb"] }` or
    `{ "continuous": { "min": 0, "max": 36 } }`), `TextAnchor`/`Shape` (snake_case), `TickInfo`,
    `ScaleInfo`, `AxisTick`, `PolarTick`, `PolarAxes`, `AxisInfo`, `LegendEntry`, `Controls`,
    `ShapeEntry`, `MarkGeometry`, `Readout`, `Scene`.
  - Field names stay the Rust field names; the snapshot is output-only (no `Deserialize`
    added for `Scene`; spec/data/state/delta carriers remain the round-trip interfaces).
- Core carrier (`carrier.rs`, `json` feature): `scene_to_json(scene) -> Result<String,
  CarrierError>` returns compact JSON (same `to_json` path as other text carriers); re-exported
  from the crate root behind `json`.
- Wasm (`fof-wasm`): `scene_json(ctx) -> object` returns the same object shape (via
  `serde_json::to_value`) for the context's current scene; unknown context rejects.
- Parity adds scene snapshot core/geometry checks and unknown-context rejection (118 checks
  total).

## Consequences

- Hosts, tests and agents can inspect the complete computed figure from wasm without pixels;
  snapshots reflect the current reader state (selection/hover/focus flags, controls, rows,
  geometry, paint elements).
- Native tests `tests/m35.rs` cover line-series scales/axes/marks/controls/readout/rows/elements,
  bar/theta tagged geometry (`rect`/`wedge`/polar axes), reader-state flags, plain scalar row
  fields and compact JSON (160 tests total); workspace clippy, wasm32 clippy, wasm build and
  parity (118 checks) pass.
