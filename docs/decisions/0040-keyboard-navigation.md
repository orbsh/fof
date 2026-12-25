# 0040 — Keyboard navigation and accessible row focus

Status: **Accepted** (2026-12-24).

## Context

ADR 0010 left keyboard/accessibility interaction open. The pointer path had hover, selection,
brush and live brush preview, but no keyboard-driven focus or activation. M34 adds a keyboard
event function, a focus field in reader state/controls, a wasm key binding and `focus`/`activate`
host events.

## Decision

- Reader state (`state.rs`): `ReaderState.focus: Option<String>` (serde default/skip when absent,
  AccWire and schema derives included); `retain_rows` prunes focus ids that no longer exist;
  `Controls.focus` exports the effective pruned focus.
- Keyboard core (`interact.rs`):
  - `Key::{ArrowRight, ArrowLeft, ArrowDown, ArrowUp, Home, End, Enter, Space, Escape}`;
  - `key_event(scene, key, extend, state) -> (ReaderState, Vec<Event>)`;
  - keyboard navigation is offered only when `interaction.select` is declared or
    `interaction.hover` is true; otherwise state and events are unchanged;
  - focus moves through visible `scene.rows` in scene order: ArrowRight/ArrowDown next,
    ArrowLeft/ArrowUp previous (clamped at the ends), Home first, End last; without a current
    focus ArrowRight/ArrowDown starts at the first row and ArrowLeft/ArrowUp at the last row;
    a focus move emits `Event::Focus { row: Some(EventRow) }` only when focus actually changes;
  - Escape clears focus and emits `Event::Focus { row: None }` only when focus was set;
  - Enter/Space activate the focused row only when selection is declared and focus resolves:
    single replaces selection with the focused row; multi replaces without `extend` and toggles
    membership with `extend`; activation emits `Event::Activate { row, selection, extend }`;
    activation without selection or without focus is a no-op with no event;
  - focus is state data (`Controls.focus`) and, when `Style.focus_color` is supplied, the engine
    repaints the focused mark through the highlight precedence (selection > hover > focus) and
    flags `MarkGeometry.focused`; hosts may omit the token and draw their own ring (M42,
    ADR 0048).
- Wasm (`fof-wasm`):
  - export `key(ctx, key, extend)` accepting DOM `KeyboardEvent.key` names (`ArrowRight`,
    `ArrowLeft`, `ArrowDown`, `ArrowUp`, `Home`, `End`, `Enter`, `Space`/`" "`, `Escape`);
    unknown keys and unknown contexts error without changing state;
  - `event_payload` adds `focus` (`{ type: "focus", row }`) and `activate` (`{ type: "activate",
    row, selection, extend }`) host events; key updates cancel active transitions, repaint and
    send events like pointer input;
  - parity adds focus navigation, activation selection, Escape clear and invalid key checks
    (115 checks total).

## Consequences

- Hosts can implement accessible chart navigation and selection with deterministic row order and
  state, without duplicating focus or selection rules.
- Native tests `tests/m34.rs` cover arrow/Home/End clamping, Enter/Space single/multi/extend
  selection, inert interactions, stale focus pruning, controls export and state JSON round-trip
  (156 tests total); workspace clippy, wasm32 clippy, wasm build and parity (115 checks) pass.
- ADR 0010 open items are now all addressed (per-series mark overrides landed in M7, ADR 0013).
