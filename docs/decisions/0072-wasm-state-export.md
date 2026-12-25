# 0072 — Wasm effective state export

Status: **Accepted** (2026-12-24).

## Context

The wasm context keeps the effective `ReaderState` (selection, hover, focus, brush, hidden
series, presentation choices, overrides), but hosts had no way to read it back for persistence,
link tokens or debugging; `scene_json` only exposes `Controls` (a subset) and `accessible_table`
only row state fields. M66 adds `state_json(id)` returning the current `ReaderState` JSON.

## Decision

- Wasm (`crates/fof-wasm/src/lib.rs`): `state_json(id) -> ReaderState JSON` serializes
  `context.doc.state` with serde defaults omitted (default state is `{}`); unknown context
  errors with `fof: unknown context {id}`.
- No core changes: `ReaderState` already derives `Serialize`/`Deserialize`.
- Native tests `tests/m66.rs` verify field serialization with defaults omitted and JSON
  round-trip for both a populated state and the default state (259 tests total).
- Wasm parity mounts a selectable bar spec with an initial `selection` state on `#host6` and
  checks initial state export, focus update after a keyboard event, state replacement via
  `apply`, and unknown-context rejection (193 checks total).

## Consequences

- Hosts can snapshot and restore effective reader state directly (complementing the link text
  token) and inspect presentation overrides that `scene_json` controls do not carry.
- Workspace clippy, wasm32 clippy, wasm build and parity (193 checks) pass.
