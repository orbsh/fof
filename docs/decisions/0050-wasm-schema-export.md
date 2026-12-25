# 0050 — Wasm schema export

Status: **Accepted** (2026-12-24).

## Context

Core exports JSON Schema for `Spec` and `ReaderState` behind the `schema` feature (M1, M3),
which agents and hosts use to understand the grammar, but the wasm carrier did not surface it,
so browser hosts and in-page agents could not reach the schema without duplicating the grammar.

## Decision

- `fof-wasm` enables the core `schema` feature and exports:
  - `spec_schema() -> string` — JSON Schema of `Spec` (same document as core `spec_schema()`);
  - `state_schema() -> string` — JSON Schema of `ReaderState` (same document as core
    `state_schema()`).
  Both return JSON text (no style or context required); serialization failures reject with
  `fof: ...`.
- Parity parses both exported strings as JSON and checks spec properties (`transforms`,
  `encoding`) plus the current transform names (`cumsum`, `window`, `fold`, `bin`), and state
  properties (`focus`, `hidden_series`, `overrides`, `selection`) (140 checks total).
- Native tests `tests/m44.rs` verify the schema text contains the grammar transforms and state
  fields and parses as JSON documents with `$schema` and expected property objects (193 tests
  total).

## Consequences

- Browser hosts and agents can discover the grammar and reader state schema at runtime, matching
  the core schema surface; the wasm bundle grows from ~1.1 MB to ~1.5 MB due to `schemars`.
- Workspace clippy, wasm32 clippy, wasm build and parity (140 checks) pass.
