# 0107 — Reentrant-safe wasm events and browser overlays

Status: **Accepted** (2026-12-26).

## Context

The browser carrier delivered `host.send(event, payload)` from inside the `RefCell`-backed
context borrow that drives pointer/keyboard/legend input. A host callback that queried the same
context synchronously — the natural way to build a tooltip from `tooltip(ctx, row_id, x, y)` or a
legend from `legend_layout(...)` on hover — re-entered the borrow and trapped with
`RuntimeError: unreachable`. FoF keeps tooltip and legend painting host-owned (ADR 0002, ADR 0038),
so the host-side rendering needs a safe query seam.

## Decision

- Input handlers in `fof-wasm` (`pointer_input`, `key_input`, `apply_legend_toggle`) now return the
  events they produce without calling the host. The wasm closures release the context borrow, then
  `dispatch_events(id, events)` clones the hooks handle and calls `host.send` for each event
  outside the borrow. `legend_click` and `legend_click_wrapped` dispatch their toggle event the same
  way before returning the payload.
- Existing event payloads, ordering, repaint timing and return values are unchanged; only the
  borrow lifetime around the JS callback changes.
- The fluxen FoF Addon module (`~/world/fluxen/assets/modules/fof/index.js`) consumes the layout
  APIs as an external host: it wraps the canvas in `data-fof-root`, renders a DOM tooltip from
  `tooltip()` on hover/leave (only when the spec declares `interaction.tooltip`), renders a bottom
  legend from `legend_layout_wrapped()` and routes clicks through `legend_click_wrapped()`.
  `options.legend = false` disables the legend overlay.
- `examples/walkthrough.py` and `examples/walkthrough_fof.py` declare `interaction.tooltip` on
  their FoF specs; the focused walkthrough's docstring notes hover tooltips and legend toggles.

## Consequences

- Hosts can query `tooltip`, `legend_layout`, `mark_hit` and other wasm functions synchronously
  inside `host.send`; the re-entrancy trap is gone for the whole event surface (hover, click, brush
  preview, key, legend toggle).
- Fluxen's walkthrough charts now show FoF-declared tooltips and clickable series legends without
  FoF owning any DOM or page styling.
- `cargo test` 358 tests, workspace + wasm32 clippy, wasm release build, browser parity 260 checks
  and the fluxen walkthrough e2e (hover tooltip text plus legend toggle) pass.
