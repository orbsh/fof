# 0074 — Wrapped horizontal legend layout

Status: **Accepted** (2026-12-24).

## Context

Host-rendered legends used a single horizontal row (`Scene::legend_layout`), so charts with
many series overflowed the view width. M68 adds wrapping at a caller-supplied width while
keeping the existing single-row and vertical layouts unchanged.

## Decision

- Core (`chrome.rs`):
  - `Scene::legend_layout_wrapped(style, origin, max_width)` lays entries horizontally and
    starts a new row (y += font_size + font_size spacing) when the next entry would cross
    `origin.0 + max_width`; non-positive/non-finite widths lay out a single row. Item boxes and
    metrics match `legend_layout`.
  - `Scene::legend_elements_wrapped(style, origin, max_width)` paints the wrapped boxes using
    the same swatch/label rules as `legend_elements`; existing `legend_elements` shares the
    same item-to-element helper.
  - `Scene::hit_test_legend_wrapped(x, y, style, origin, max_width, tolerance)` returns the
    first wrapped entry containing the point, using the shared item hit helper.
- Interaction (`interact.rs`): `toggle_legend_wrapped` matches `toggle_legend` semantics
  against the wrapped layout; both share `toggle_legend_hit`. Re-exported from the crate root.
- Wasm (`crates/fof-wasm/src/lib.rs`): exports `legend_layout_wrapped(id, x, y, max_width)`,
  `legend_hit_wrapped(id, x, y, origin_x, origin_y, max_width, tolerance)` and
  `legend_click_wrapped(id, x, y, origin_x, origin_y, max_width, tolerance)`; layout item JSON
  matches `legend_layout`.
- Native tests `tests/m68.rs` cover wrapped row placement and non-positive width fallback,
  wrapped elements plus hit testing including row gaps, and toggle/miss behavior (265 tests
  total).
- Wasm parity mounts a four-series line spec on `#host6` and checks wrapped layout rows,
  wrapped hit testing and wrapped click toggling with state export (198 checks total).

## Consequences

- Hosts can wrap dense legends at any width and reuse the same layout, hit and click rules;
  existing `legend_*` exports keep their signatures and behavior.
- Workspace clippy, wasm32 clippy, wasm build and parity (198 checks) pass.
