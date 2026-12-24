# 0009 — Data deltas, reader state and the canonical build (M3)

Status: **Accepted** (2026-12-24, implemented in `crates/fof`). Verified: `cargo test --features
schema,png` (43 tests) and clippy clean.

## Context

M1/M2 took a spec with inline data and drew it. M3 makes the two inputs promised by ADR 0004
first-class and separate: data as a table of rows by id with deltas, and reader state as a value
(presentation choices: coordinate, mark, stack mode, hidden series, per-series overrides). The
scene becomes a function of `(spec, data, reader_state)`; every state update is a complete value,
never a patch.

## Decision

**Data seam.** `DataDelta { append: Vec<Row>, update: Vec<Row>, remove: Vec<String> }` is applied
with `Data::apply_delta(&mut self, &delta)`:

- `append` adds new rows at the end (ids non-empty, not already in the table, unique within the
  append list); `update` replaces an existing row's `fields` in place, keeping its position; `remove`
  drops rows by id.
- A delta is atomic: every error is collected first and the table is left unchanged when any
  diagnostic is produced. Diagnostics use paths under `delta` (`delta.append[1].id`,
  `delta.remove[0]`) and the same row-shape codes as validation (`empty_row_id`, `duplicate_row_id`,
  `unknown_row_id`, `conflicting_delta_row`, `row_fields_not_map`, `row_field_not_scalar`,
  `duplicate_row_field`, `non_finite_number`, `empty_field_name`). A row id may not appear in two
  sections of one delta.

**Presentation declarations.** `Spec.presentation: Presentation` declares what the reader may
switch: `coordinates: [coordinate]`, `marks: [mark]`, `stack: [stack_mode]`. The default is an
empty presentation: the engine offers no switches and the reader state must not choose one. Each
choice is data:

- `ReaderState { coordinate: Option<Coordinate>, mark: Option<Mark>, stack: Option<StackMode>,
  hidden_series: Vec<String>, overrides: Vec<SeriesOverride> }` (all optional/defaulted; a complete
  state is passed to every build).
- `StackMode` is `off`, `x` or `y`. The spec's own stack transform (at most one `stack` transform,
  which validation still checks against the position scale) sets the default mode; a reader state
  choice that differs from it must be listed in `presentation.stack`, otherwise the build fails
  with `state.stack`.
- A `coordinate` or `mark` choice that differs from the spec's must be listed in the
  corresponding presentation list (`state.coordinate`, `state.mark`). An effective mark switch
  re-validates the spec with the new mark (for example, switching to `bar` on a point-scale x
  fails validation).
- `hidden_series` names series labels (the declared series field's values); every label must
  exist in the data and appear once. `overrides` are per-series `{series, color?, mark?}`; series
  must exist and be overridden once. `Color` is `{r, g, b, a}` in JSON.
- A per-series `mark` override that differs from the effective mark is refused with
  `state.overrides[i].mark` in this revision (the renderer draws one mark kind per scene).
- `ReaderState` is serialisable and has a JSON Schema (`state_schema()` behind the `schema`
  feature).

**Canonical build.** `build_scene_with(spec, data, state, view, style)` is the M3 form of
`scene = f(spec, data, state)`; `build_scene(spec, view, style)` is the same with `spec.data`'s
inline rows and an empty state.

- The effective spec is `spec` with the supplied data and the state's coordinate/mark choices;
  it is validated as a whole (all diagnostics with their spec paths).
- The transform pipeline runs over the data (`filter`, `sort`, `aggregate`; `stack` is a layout
  state handled by the scene; `dodge` and `smooth` are still refused loudly).
- Series labels are collected in first-appearance order over all evaluated rows. Hidden-series
  rows are removed from the visible set: scales, axes and mark geometry are computed from visible
  rows, while series order, colour domains and legend entries stay over all rows so hiding a
  series does not reassign colours. `Readout.rows_hidden` counts hidden rows; every row hidden is
  reported as `no visible rows` when the figure would otherwise be empty.
- Colour overrides replace a series' colour (in marks and legend). Colour assignment still cycles
  `Style::series_colors`; the core has no colour literals.
- `Scene.controls` exports the control surface as data: the presentation's available coordinates,
  marks and stack modes, the current coordinate, mark and stack mode, and legend entries
  `{series, color, hidden}` in series order. With no presentation the lists are empty; with no
  series the legend is empty.

**Stack layout.** When the effective stack mode is `x` or `y` it applies to `bar` marks: a vertical
bar (x band, y linear) stacks on `y`, a horizontal bar (x linear, y band) stacks on `x`; any other
mark or axis is refused (`state.stack` when chosen by the reader, else `transforms[i]`). Bars are
stacked per band category in category first-appearance order, then per series in series
first-appearance order (no series field: rows stack in row order), accumulating a running base
and top; the linear domain spans zero and all base/top extents; each segment is drawn from its
base to its top. Hidden series are absent from the stack and the stack reflows.

## Consequences

- `build_scene_with` is pure in `(spec, data, state, view, style)`; replaying a state snapshot
  rebuilds the same scene.
- Data streaming uses id-keyed deltas; invalid deltas cannot corrupt the table.
- Reader choices are bounded by the spec: an undeclared switch fails with a path instead of being
  applied silently.
- Deferred to later milestones: selection/hover/brush state and hit testing (M4), stacking for
  line/area, `dodge`/`smooth`, per-series mark overrides, and the rule for pruning selection when
  rows disappear.
