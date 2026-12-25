# 0010 — Hit testing, interaction events and reader interaction state (M4)

Status: **Accepted** (2026-12-24, implemented in `crates/fof`). Verified: `cargo test --features
schema,png` (55 tests) and clippy clean.

## Context

ADR 0002 departure 3 requires interactivity to be data in the spec ("whether marks are
selectable or brushable; the engine ships no defaults"), and ADR 0004 exposes three seams:
reader state in/out (selection set, hover, brush range), events out (row identity, series,
values, pointer context) and scene introspection (hit-test queries and data↔pixel mapping).
M3 added presentation state; M4 adds the interaction half.

## Decision

**Interaction declaration.** `Spec.interaction: Interaction` (default empty: no hover, no
selection, no brush):

- `select: Option<SelectMode>` (`single` | `multi`); absent means marks are not selectable.
- `hover: bool`; false means pointer moves report nothing.
- `brush: Option<LayoutAxis>` (`x` | `y`); absent means no brush. Validation requires the
  brushed axis to have a `linear` scale (`brush_requires_linear` at `interaction.brush`).
  The scene exports `Controls.interaction` so a host sees the available actions as data.

**Reader state.** `ReaderState` gains `selection: Vec<String>` (row ids, row identity is
`data.id`), `hover: Option<String>` and `brush: Option<Brush>` with
`Brush { axis: LayoutAxis, min: f64, max: f64 }` in data units (`min <= max`). Selection is a
set stored in first-selection order. `ReaderState::retain_rows(&data)` drops selection and hover
ids that are not in the table and deduplicates selection. The build applies the same rule: stale
ids are pruned from `Controls.selection`/`Controls.hover`; a whole-spec replacement follows the
same rule (ids that still exist survive, absent ids are pruned — no implicit clear). Programmatic
selection is just a state value, no pointer event required.

A state `brush` must match the offered axis and be finite with `min <= max`; otherwise the
build fails with `state.brush`.

**Scene.** `Scene` now carries the visible evaluated `rows`, the effective `encoding` and the
`series_field`; `MarkGeometry` gains `selected` and `hovered` flags (true when any of the mark's
rows is selected/hovered). `Controls` exports `interaction`, effective `selection`, `hover` and
`brush` in addition to the M3 controls. `Style` gains `selection_color` and `hover_color`
(`Option<Color>`); when set, the paint list repaints selected marks with `selection_color` and
hovered marks with `hover_color` (selection wins; `None` keeps the series colour, the flags still
report the state).

**Hit testing and data↔pixel mapping.** `Scene::hit_test(x, y, tolerance)` returns the topmost
hit (`hit_test_all` returns every hit in draw order); the tolerance is explicit and clamped to
`>= 0`. `Hit { mark, row, series }`:

- rect/circle: containment (rect expanded, circle radius plus tolerance);
- polyline: distance to the nearest segment `<= tolerance`, resolving to the nearer endpoint's
  row (rows and points correspond for line marks);
- polygon: inside, or within tolerance of an edge, resolving to the nearest top-vertex row (the
  first `rows.len()` polygon vertices are the area's row vertices).

`Scene::pixel_at_value(channel, value)` and `Scene::value_at_pixel(channel, pixel)` map linear
position channels; `value_at_pixel` clamps to the scale range. Band/point channels return `None`.

**Events.** `events(scene, pointer, reader_state) -> (ReaderState, Vec<Event>)`, with pointer
input `PointerEvent::{Move{x,y}, Leave, Click{x,y,extend}, Brush{start,end}}` in view pixels and
exported `HIT_TOLERANCE = 4.0` used by `events`. `EventRow { id, series, fields }` carries row
identity, its series label and its field values; events also carry pointer coordinates.

- Unoffered interactions (no hover/select/brush declared) leave the state untouched and emit
  nothing.
- `Move` (hover declared): hit-test with `HIT_TOLERANCE`, set `hover` to the topmost hit row or
  `None`, emit `Event::Hover { row: Option<EventRow>, x, y }` (every move, for pointer context).
- `Leave` (hover declared): clear `hover`, emit `Event::Leave`.
- `Click` (selection declared): hit-test; `single` replaces selection with the clicked row (or
  clears on empty space); `multi` with `extend = false` replaces/clears, with `extend = true`
  toggles the clicked row (empty space with `extend = true` keeps selection). Emit
  `Event::Select { row: Option<EventRow>, selection, x, y }`. `extend` has no effect in single
  mode.
- `Brush` (brush declared): map the pointer's axis coordinates through `value_at_pixel` (clamped),
  order to `min <= max`, select every visible row whose axis field value is a number inside the
  inclusive range, set `brush = Some(Brush { axis, min, max })`, and emit
  `Event::Brush { axis, min, max, rows, start, end }`. Selection is replaced by the brushed rows.

## Consequences

- Hit testing, data↔pixel mapping and events are pure scene queries; an LLM, test or host can
  ask what is under a point and replay state + pointer without pixels.
- Selected/hovered state is visible both in the scene fields and, when the style supplies
  tokens, in the paint list (SVG and PNG backends automatically show highlights).
- Selection survives streaming appends by id; removed rows are pruned via the same rule.
- Deferred items (all addressed): cross-chart linkage channel (settled in M13, ADR 0019: local
  value slot via `LinkSlot`, `link_slot_from_selection`, `linked_rows`, `state_with_link`),
  in-progress drag state (landed M31, ADR 0037), tooltip content layout (landed M32, ADR 0038),
  axis/legend hit testing (landed M33, ADR 0039), keyboard/accessibility interaction (landed
  M34, ADR 0040); per-series mark overrides landed in M7 (ADR 0013).
