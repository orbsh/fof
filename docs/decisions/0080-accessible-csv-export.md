# 0080 — Accessible table CSV export

Status: **Accepted** (2026-12-24).

## Context

The accessible table (`Scene::accessible_table`) exposed the visible rows as a JSON-friendly
structure, but hosts and LLM consumers also need a plain tabular text export. M74 adds CSV
serialization of that table in core and a wasm `csv(ctx)` export.

## Decision

- Core (`access.rs`): `AccessibleTable::to_csv()` renders header row `columns` and each row of
  `rows` as RFC 4180-style CSV with `\n` line endings including a trailing newline; cells are
  quoted only when they contain `,`, `"`, CR or LF, with inner quotes doubled; values use the
  same `Datum::label()` strings as the accessible table.
- Core (`access.rs`): `Scene::to_csv()` is a convenience wrapper around
  `self.accessible_table().to_csv()`.
- Wasm (`crates/fof-wasm/src/lib.rs`): `csv(id) -> string` returns the current scene CSV; unknown
  contexts reject like other queries.
- Native tests `tests/m74.rs` cover header/row/column ordering with a declared series field,
  comma/quote/newline escaping, scalar labels (bool/null/number), and empty table output
  (`id\n`) (283 tests total).
- Wasm parity mounts simple and escaped row specs on `#host6` checking exact CSV strings
  (210 checks total).

## Consequences

- Hosts can export the same tabular data shown to screen readers as CSV without re-deriving
  columns; quoting is deterministic and minimal.
- Workspace clippy, wasm32 clippy, wasm build and parity (210 checks) pass.
