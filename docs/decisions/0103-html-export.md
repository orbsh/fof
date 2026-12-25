# 0103 — HTML accessible table export

Status: **Accepted** (2026-12-25).

## Context

Hosts that embed FoF figures may want the accessible table readout rendered directly as HTML
for screen readers or DOM overlays without reimplementing cell escaping. M97 adds an HTML
export alongside CSV (ADR 0080) and Markdown (ADR 0091).

## Decision

- Core (`access.rs`): `AccessibleTable::to_html()` renders
  `<table>\n<thead>\n<tr><th>…</th>…</tr>\n</thead>\n<tbody>\n<tr><td>…</td>…</tr>\n…</tbody>\n</table>\n`.
  Cells and headers escape `&`, `<`, `>`, `"`, `'` (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&#39;`);
  `\r\n` and lone CR/LF become `<br>` (matching Markdown export's single-line cells). Empty
  tables still emit the header and an empty `tbody`. `Scene::to_html()` delegates to the
  accessible table.
- Wasm: new `html(id) -> string` thin wrapper over `Scene::to_html()`; unknown context rejects
  with `fof: unknown context {id}`.
- Wasm parity mounts `csvSpec` and `csvEscapedSpec` on `#host6` and compares exact HTML strings,
  including `&quot;` escaping (254 checks total).
- Native tests `tests/m97.rs` cover special-character escaping and newlines, header/visible-row
  exact output, empty table, and scalar labels including null (349 tests total).

## Consequences

- Hosts can embed the accessible table as HTML with the same cell semantics as CSV/Markdown.
- Workspace clippy, wasm32 clippy, wasm build and parity (254 checks) pass.
