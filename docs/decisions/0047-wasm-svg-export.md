# 0047 — Wasm SVG export

Status: **Accepted** (2026-12-24).

## Context

Core `to_svg(scene, style)` has rendered the paint list as an SVG document since M1, but the wasm
carrier exposed only canvas pixels and readouts, so browser hosts could not download or serialize
the current figure as vector output. M41 adds a wasm `svg(ctx)` export over the existing writer.

## Decision

- Wasm (`fof-wasm`): `svg(ctx) -> string` returns `fof::to_svg(scene, style)` for the context's
  current scene and stored style (font-family token); unknown context rejects.
- The export reads the same paint list as the canvas, so reader-state effects (selection/hover
  highlight colours, hidden series, brush/state) and spec-driven chrome (axes, text, marks) are
  present in the SVG; the host-rendered legend remains outside the paint list as in ADR 0002.
- Text and font-family attribute escaping follows the core writer (markup characters escaped).
- Parity adds document header/body, mark counts and unknown-context checks on the line-series
  scene (134 checks total).

## Consequences

- Hosts and agents can export the current figure as a self-contained SVG without duplicating the
  paint list; no new core features or dependencies are required.
- Native tests `tests/m41.rs` cover SVG header/marks/axes/closing, selection/hover/hidden-series
  state effects and markup escaping in labels and font-family (183 tests total); workspace clippy,
  wasm32 clippy, wasm build and parity (134 checks) pass.
