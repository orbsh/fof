# 0048 — Focus highlight painting and focused mark geometry

Status: **Accepted** (2026-12-24).

## Context

M34 added keyboard focus state (`ReaderState.focus` / `Controls.focus` / `focus` events) but
deliberately left focus unpainted: hosts had to draw a focus ring from `Controls.focus`. M42
closes that gap in the engine with an optional style token and per-mark focus flags, mirroring
the existing selection/hover highlight path.

## Decision

- Style (`scene.rs`): `Style.focus_color: Option<Color>` with `#[serde(default)]` so existing
  style payloads without the token remain valid; `None` leaves focused marks in their normal
  colour.
- Highlight precedence (`highlight`): selection (`selection_color`) wins, then hover
  (`hover_color`), then keyboard focus (`focus_color`), otherwise the base fill; the focused mark
  is any mark whose rows include the effective focused row.
- Mark geometry (`scene.rs`, `compose.rs`, morph transition): `MarkGeometry.focused: bool`
  parallel to `selected`/`hovered`, true when any row of the mark is the reader's focused row;
  serialized in snapshots (`marks[i].focused`); copied through morph and composition geometry.
- All mark renderers (bar, point, line, area, rect, rule, text, theta/polar bars, polar points)
  pass focus through their fill/highlight path; grouped path marks (line/area) use "any member
  row focused" like hover/selection.
- Wasm parity adds `focus_color` to the style and checks focus highlight paint + focused mark
  flag after `key(ctx, "ArrowRight")`, and clearing after Escape (136 checks total).

## Consequences

- Keyboard navigation now has a visible default engine highlight when the host supplies
  `focus_color`, while hosts retaining custom focus rings can omit the token and read
  `Controls.focus`/`MarkGeometry.focused`.
- Native tests `tests/m42.rs` cover focus paint and geometry flags, selection > hover > focus
  precedence, `None` focus color behavior, grouped path focus, optional JSON style token and
  point mark focus (187 tests total); workspace clippy, wasm32 clippy, wasm build and parity
  (136 checks) pass.
