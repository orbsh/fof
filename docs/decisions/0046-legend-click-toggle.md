# 0046 — Legend click toggle

Status: **Accepted** (2026-12-24).

## Context

M33 exposed deterministic legend layout and hit testing (`Scene::legend_layout` /
`Scene::hit_test_legend`, wasm `legend_layout` / `legend_hit`), and `ReaderState.hidden_series`
already hides series in scene building. Hosts still had to duplicate the toggle rule and state
update. M40 adds the click-to-toggle behavior in core and wasm.

## Decision

- Core (`interact.rs`): `toggle_legend(scene, style, origin, orientation, tolerance, point,
  state) -> (ReaderState, Option<Event>)`:
  - hit tests the legend at `point` with the same metrics/tolerance as `hit_test_legend`;
  - on a hit, toggles that entry's series in `state.hidden_series` (remove all existing
    occurrences, then push once when hiding; `hidden = !hit.hidden` from the scene's current
    legend entry flag);
  - emits `Event::LegendToggle { series, hidden, hidden_series }` with the next state's effective
    hidden list; on a miss returns the unchanged state and `None`.
- Wasm (`fof-wasm`):
  - `legend_click(ctx, x, y, origin_x, origin_y, horizontal, tolerance) -> payload | null`
    performs the toggle, rebuilds/repaints the scene (clearing any active transition), sends the
    `legend_toggle` host event (`{ type, series, hidden, hidden_series }`), and returns that same
    payload (or `null` when nothing was hit); build failures revert the state and report the
    error attribute; unknown context rejects.
- Parity mounts a two-series legend spec on `#host6`, checks hide/restore, hidden flags,
  `legend_toggle` event emission, miss null and unknown-context rejection (131 checks total).

## Consequences

- Hosts get a complete legend interaction loop (layout, hit, toggle, event, repaint) without
  reimplementing state rules; `legend_hit` remains available for custom behavior.
- Native tests `tests/m40.rs` cover hide/restore state and events, mark/legend updates, misses
  and empty legends, multiple toggles in click order with vertical layout, tolerance and duplicate
  `hidden_series` cleanup (180 tests total); workspace clippy, wasm32 clippy, wasm build and
  parity (131 checks) pass.
