# 0091 — Accessible table Markdown export

Status: **Accepted** (2026-12-24).

## Context

CSV export (ADR 0080) gave hosts a plain tabular export; LLM-first consumers frequently want a
ready-to-paste Markdown table as well. M85 adds Markdown serialization of the accessible table
in core and a wasm `markdown(ctx)` export.

## Decision

- Core (`access.rs`): `AccessibleTable::to_markdown()` renders `| header | ... |`, a `| --- |`
  separator row, then one row per `rows` entry using the same `Datum::label()` strings and
  `\n` line endings; cell text replaces `\` with `\\`, `|` with `\|`, `\r\n` with `<br>`, and
  remaining CR/LF with `<br>` so rows stay single-line.
- Core (`access.rs`): `Scene::to_markdown()` delegates to the accessible table.
- Wasm (`crates/fof-wasm/src/lib.rs`): `markdown(id) -> string` returns the current scene's
  Markdown table; unknown contexts reject.
- Wasm parity mounts simple and escaped row specs on `#host6` checking exact Markdown strings
  (232 checks total).
- Native tests `tests/m85.rs` cover header/rows with a series field, pipe/backslash/newline
  escaping, scalar labels/content-safe labels, and empty table output (`| id |\n| --- |\n`)
  (316 tests total).

## Consequences

- Hosts can embed the accessible table in Markdown answers directly; escaping is deterministic.
- Workspace clippy, wasm32 clippy, wasm build and parity (232 checks) pass.
