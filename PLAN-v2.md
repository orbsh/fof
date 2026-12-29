# FoF v2 plan

Status: landed on `main` (fast-forwarded from `v2`). v2 was a breaking rewrite of the grammar
and the rendering model; the old v1 API is superseded and no compatibility shims are kept.

## Goal

One semantic model for charts, tables and linked views:

- two position axes with explicit transforms, not per-chart special cases;
- only two coordinates: `cartesian` and `polar`;
- marks describe glyph style, not chart types (`area` is a line style, not a mark);
- one OKLCH colour scheme with generated, stable category colours;
- a shared workspace model so a chart and a table can show the same data, stay linked,
  edit the same source, and expose events to external hosts.

The v1 vocabulary is closed; v2 replaces `theta`, the `area` mark, the old colour palette
arrays and the strict semantic validation with the mechanisms below.

## 1. Data model and validation

- The data model is series-oriented: one category/position axis plus one or more aligned series
  (two-dimensional for now; higher dimensions are out of scope).
- Structural validation only: series lengths align, referenced fields exist, numeric scales
  receive finite numbers. No chart-semantic rejection of combinations that can be drawn.
- Negative values are data, not errors:
  - cartesian linear axes naturally extend into all four quadrants;
  - polar radial axes map a domain containing negatives with zero as an inner ring: if
    `min < 0`, a radial domain `[min, max]` maps to the plot radius range, with the zero ring
    at `r0 = -min / (max - min)` across that range; if `min >= 0`, zero is the centre;
  - angular width weights (category-axis weights used by pie) must be non-negative because
    they are lengths; a negative weight is rejected by the axis layout, not silently folded.
- Log scales keep their mathematical domain (strictly positive); that is a scale rule, not
  generic data validation.

## 2. Axes, coordinates and composition

Two position axes, each with a role and transforms:

- **Continuous axis**: scale transform (`identity`, `log`, `sqrt`, `area`/power family later).
  The scale transform changes the positional mapping only; data values, tooltips and
  statistics keep the original values. A data `Transform::Log`/`Exp` changes field values
  and tooltips instead.
- **Category axis**: layout transform over category intervals:
  - equal width (default);
  - unequal widths/weights (`weights` supplies a non-negative weight per category; used by the
    canonical pie chart);
  - spacing/offset control (for non-uniform category gaps; no formula beyond explicit per-category
    intervals yet);
  - subdivision (`dodge`): split a category interval into series sub-slots; orientation follows
    the axis, so horizontal dodge follows naturally from an axis swap;
  - a category axis can reference a value field for weights; a unit/full radial extent
    (`extent = 0..1` or a radial band) lets pie bars fill the radius while value is encoded by
    angular width.
- **Coordinates**: only `cartesian` and `polar`.
  - cartesian: x→horizontal, y→vertical;
  - polar: x→angle (from top, clockwise), y→radius;
  - swapping axis roles/flipping orientation is an axis option, not a new coordinate or mark.
    Horizontal bars, horizontal dodge, rose↔stacked-bar-pie flips all fall out of the swap.
- **Marks**: `bar`, `line`, `point`, `text`. (`rect`/`rule` removed from the 2D mark vocabulary by ADR 0111: heatmap is a 3D-data mark; reference lines are annotations.)
  - `bar`: interval on the category axis and value extent on the continuous axis; bar
    orientation follows the axes; under polar, category-angle + value-radius is a rose,
    category-angle weighted widths + unit radius is a pie (option B), value-angle + stack +
    category-radius is the flipped horizontal stacked-bar pie.
  - `line`: stroke with optional fill style (baseline fill, closed fill, polar fill), optional
    visual smoothing and opacity. There is no `area` mark. Stacking is a value-axis layout
    combined with line fill when desired.
  - `point`: point glyph with optional size/shape/colour; size uses a scale transform
    (area rendering can use `sqrt`/area scale).
  - `text` keeps its geometric role and gains a clear mark × coordinate
    support matrix; unsupported combinations fail validation, not mid-render.
- **Stack** is a value-axis layout, not a data transform; **dodge** is a category-axis
  subdivision. Both are explicit axis-layout operations and are mutually exclusive on the same
  axis. Smoothing for statistics remains a data transform.

Canonical chart compositions are combinations of the above; no chart-type enum exists.
LLM-generated "chart type" is only a default composition; the reader can switch axes,
orientation, coordinate, fill/closure and smoothing in the UI.

## 3. Colour scheme (OKLCH)

Replace the v1 palette arrays with one global `ColorScheme` (local chart overrides allowed):

- All generated colours are OKLCH: `L` lightness, `C` chroma, `H` hue angle in degrees.
- Defaults are a Morandi-like low-chroma, mid-lightness palette; `L`, `C` and the hue interval
  are configurable globally and partially overridable per chart and per category/data role.
- Category colours are generated, not enumerated by the user:
  - auto categories are sorted deterministically; capacity is the smallest `2^n >= k` slots;
  - auto colours use slot-centre hues inside a non-wrapping `[start, end]` interval;
  - category names are placed with a stable fixed-seed hash; collisions linear-probe to the
    next free slot; auto colours never repeat and never wrap the hue interval;
  - explicit category colours are pinned and bypass the hash, slot capacity and L/C limits;
  - when capacity doubles, automatic colours may all change (accepted trade-off); within one
    capacity, row order/filtering does not change assignments.
- Data colours are configured separately from category colours: a continuous scale can vary
  L/C/H as configured (default perceptual sequential progression, not a full hue rainbow),
  interpolates in OKLCH, gamut-maps to sRGB and preserves alpha.
- Highlighter colours (hover/focus/selected) are derived from the base OKLCH colour by
  configurable L/C deltas, not independent arbitrary palette slots; explicit style colours can
  still override.
- Legend swatches and mark paint use the same colour source. Discrete colour channels get
  discrete legend entries even without `series`; continuous colour uses `ColorLegend`.
- Colour configuration is part of the shared workspace/theme state. Chart-embedded controls
  edit the same state exposed to external callers; external parameter changes update the
  controls too. UI must not keep separate copies of the palette.

## 4. Table and workspace model

A table is a sibling view over the same data model, not a mark or coordinate:

- Shared `WorkspaceState`: dataset/source, shared filter/query, selection/hover/focus,
  chart view state and table view state.
- `ChartView`: FoF spec + reader/presentation state.
- `TableView`: column projection/order, sort, page/page size, local filter, cell editing,
  row identity and selection/highlight flags.
- Shared operations: cell edit writes a dataset delta and both views update; shared filter and
  selection update both; sort/projection/page are view-local by default (table sort does not
  reorder a line path; paging does not truncate the chart unless an explicit page scope is
  selected); selection is keyed by row identity and survives paging.
- ViewModel/state is a deterministic value with `Action -> new State + Effects` reducers
  (unidirectional; no DOM in core). Leptos binds signals to the same state; a thin adapter
  exposes the state/actions to fluxen and wasm/JS. The core does not depend on Leptos.
- Backend seam: local in-memory row source by default; `TableQuery`/`RowPage`/`DatasetDelta`
  adapter traits allow server-side filter/sort/page and async revisions without putting HTTP
  in FoF core.

## 5. Overlay slots, external content and events

- Generalise tooltip/legend overlays into anchored overlay slots:
  slot id, kind, pixel anchor, data coordinate/row/series payload, placement constraints.
- Hosts mount external DOM/Leptos/fluxen content and asset providers (including images in
  tooltips) into slots. FoF owns layout/anchor data, never DOM or network loading.
- Data↔pixel mapping must work for all coordinates and scales, not only cartesian linear, so
  external content can be anchored at any chart position.
- All reader and table operations emit a typed event stream with state snapshots/deltas
  (hover, select, brush, legend toggle, presentation/coordinate change, table edit/filter/
  sort/page, overlay actions). External callers subscribe, and can feed actions back into the
  same state model.

## 6. Module layout and milestones

v2 work happens on branch `v2`; `main` remains the v1 baseline until the rewrite passes its
checks and fluxen is migrated.

Planned modules/crates under `crates/fof` (names finalised while implementing):

- `spec` / `data`: series/axes grammar and structural validation;
- `axis` / `scale`: continuous scale transforms and category-axis layout transforms;
- `color`: OKLCH conversion, ColorScheme, category hash slots, continuous/data colours;
- `scene` / render: generic axis-interval renderer, mark glyph styles, cartesian/polar;
- `table`: TableModel and table view state;
- `workspace`: WorkspaceState, actions, reducer, events, overlay slots;
- `fof-wasm`: bindings for JS Addon;
- `fof-leptos`: optional thin Leptos adapter;
- fluxen integration: tiles (including 2D table mode), external mounts, walkthrough.

Milestones:

1. **V2-1 Colour foundation** — landed and wired into `Style`/`Scene` via `color_scheme`
   (category fills/legend — including discrete colour-channel legends and visibility without a
   declared `series` — continuous colours, OKLCH highlight); legacy palette arrays are removed
   and `Style.color_scheme` defaults to the Morandi scheme when omitted in JSON.
   Covers OKLCH conversion/gamut, ColorScheme config, category hash slots + explicit pins,
   continuous data colour mapping, deterministic unit tests.
2. **V2-2 Grammar and axis engine** — in progress: axis primitives (`ScaleTransform`,
   `CategoryLayout`, weighted/explicit intervals, subdivision/dodge), monotone visual smoothing
   `monotone_smooth`), removal of `theta`/`area`, line fill/smooth/closed styles, and a
   `sqrt` continuous scale (area-proportional radius, including polar bars) and early validation
   of the polar mark×coordinate matrix (`UnsupportedCoordinateMark`, polar bar band-x and
   linear/sqrt radius) landed; next wire generic axis transforms and two-axis spec into the
   scene and simplify validation.
3. **V2-3 Category layout and coordinate** — in progress: weighted category bands,
   `axis_layout.unit_extent` (pie B / donut rings on polar bars) and `axis_layout.band_occupancy`
   (explicit category band gaps/spacing), and stacked polar-bar unit extent (per-category radial
   stack normalisation), `axis_layout.flip` (channel swap for horizontal bars/axis flip),
   `axis_layout.category_intervals` (explicit unequal/gapped category intervals), dodge
   subdivision wiring in layout (flip swaps dodge/stack transform axes too, so horizontal dodge
   follows from axis flip) and polar wedge hit testing landed.
4. **V2-4 Workspace and table** — landed: `TableModel`/`TableViewState`, `WorkspaceState` +
   actions/effects, selection modes, linked shared filter/selection/edits, table-local
   projection/sort/page/local filter, `chart_spec`/`chart_reader_state` binding, backend-facing
   `TableQuery`, JSON shapes for actions/state, shared `WorkspaceState.color_scheme`
   (`SetColorScheme`, `SetColorOverride`, `SetColorParams` actions + `chart_style`),
   `ApplyDelta` atomic row deltas and full-dataset `SetData` pruning deleted selection, shared presentation/brush/legend state (`SetCoordinate`/`SetMark`/`SetStack`/
   `SetBrush`/`ToggleSeries` bound through `chart_reader_state`, `ChartView` bound spec+reader
   pair and bound `chart_scene`/`overlay_slots` helpers exposed from
   `WorkspaceState`/`WorkspaceSignal`), `TableSource`/`RowPage` backend seam
   (`DatasetDelta` alias; `Data` itself implements local filter/sort/page as the default source),
   `table_model_from_page`/`WorkspaceState::remote_table_model` turning backend `RowPage`s into
   rendered models with projection/selection/hover/focus/revision, `TableModel.sort`/`revision`,
   and wasm exports `table_model`, `workspace_reduce`, `workspace_table_model`,
   `workspace_chart_view` and `workspace_controls` (plus `WorkspaceState::controls` /
   `WorkspaceSignal::controls` chart-embedded control descriptors derived from the shared
   presentation/colour/legend state, so external changes update the next snapshot; standalone
   `ChartControls::for_spec` / wasm `chart_controls` for single-chart hosts; select options
   expose the universal coordinate/mark/stack vocabulary (initial spec values are
   recommendations; incompatible reader-only combinations fall back instead of being rejected);
   `TableControls`
   (`WorkspaceState::table_controls`, `WorkspaceSignal::table_controls`, wasm
   `workspace_table_controls`) describe column visibility, sort indicators, paging and local
   filter; explicit `SetTablePageScope` restricts `chart_spec` rows to the current table page
   while capping/order otherwise remain view-local). fluxen's `examples/yaml/` and `stage` gateway host the
   runnable examples (YAML cases → acc `spec/data/state` via the local HTTP mirror; wasm
   `decode_*_acc` exports; generated index + per-case fixed HTML pages).
5. **V2-5 Host integration** — overlay slot/event foundation, `OverlayProvider`/
   `OverlayRegistry`, scene mark anchors, guide-based tooltips (vertical x guides for cartesian
   lines with intersection dots and cross-series comparison, horizontal bar-top guides with L/C
   block highlight, radial polar-line guides and concentric polar-bar rings), wasm table/tooltip
   layout row identity and full-row payload for host-rendered overlays, workspace exports
   (`workspace_reduce`, `workspace_table_model`, `workspace_chart_view`), optional `fof-leptos`
   `WorkspaceSignal` adapter, fluxen Addon guide lines,
   fluxen Addon table display mode (`options.table`, `table_model`, sortable headers, cross-column
   local filter with numeric equality, page-size selector, column visibility, inline cell edit,
   row hover/selection/page events, page-scope toggle), chart built-in settings panel present on
   every chart (gear at the legend-opposite corner sliding a panel from the right; universal
   coordinate/mark/stack switches, OKLCH lightness/chroma, category colours, legend toggles
   reporting `legend_toggle`, other edits reporting `control`, and a colour reset),
   polar data↔pixel mapping (`polar_pixel_at`/`polar_pixel_at_label`, wasm exports), overlay slot
   payload builders and `OverlayPlacement` size constraints, host overlay events fed back into
   host overlay events fed back into the reducer (`WorkspaceAction::OverlayEvent`) and polar weighted donut walkthrough landed; parity rebuilt against wasm and passes 264/264 checks with zero errors.
6. **Continuous-axis wheel zoom** — landed: hovering a continuous cartesian axis highlights it (the
   axis line thickens in the style's hover colour, falling back to the axis colour); the wheel
   zooms that axis around the pointer position (cursor-anchored in transformed scale space, so
   log/time/sqrt/linear all keep the pointer's data value fixed), double-click resets the hovered
   axis, and marks are clipped to the plot rectangle while zooming. Zoom state lives in
   `ReaderState.zoom` / `WorkspaceState.zoom` (`AxisZoom`, `SetZoom`), emits a `zoom` event, and
   flow-through syncs with linked table hosts; the default state is unzoomed and keeps all data
   inside the canvas. Core tests in `crates/fof/tests/v2_zoom.rs`; stage/Chromium verified the
   hover highlight, x-axis zoom anchor, clipping and double-click reset.

Latest presentation polish: line fills paint translucent polygons (30% of the resolved colour
alpha) with the full-colour line stroke on top; bars use the same translucent fill; the
universal surface options (`ReaderState.fill`/`stroke`, `WorkspaceAction::SetFill`/`SetStroke`,
`ChartControls.fill`/`stroke` and the Addon's fill/stroke pill group) follow mark defaults:
bar/point/text fill by default with optional stroke (bar/line), line strokes by default with
optional fill; category colour pickers are the fluxen-style OKLCH field (swatch + `oklch()`
literal opening L/C/H sliders with numeric boxes and colour bars, converted to the FoF sRGB
`Color` token); the Addon cross-fades every control/legend/category change over ~220ms
(prefers-reduced-motion respected) and the settings panel closes on outside pointer-down,
focus loss, or Escape; canvas marks are clipped to the plot rectangle only while an axis zoom is
active (non-zoomed line/point strokes are not cut at the domain edge), and the Addon legend and
gear sit in an expanded top margin. Non-active hover events (`hover`, `leave`, `table_hover`)
pass through a trailing debounce (default 100 ms, `options.hover_debounce_ms`; row dedupe keeps
one event per entered row), while click/keyboard events stay immediate; raw `events: "all"`
telemetry bypasses the debounce.

Known gaps:
- No open core v2 gaps recorded. (Line-guide snapping, mark-geometry intersection points for
  cartesian and polar lines, bar-guide x-range gating and discrete-colour comparison labels have
  landed; stage visual review still recommended through fluxen examples 34 and 37.)
- Stacking over continuous/time axes landed: line and bar stacks now group rows by the shared
  category/position datum instead of requiring a band/point category scale; vertical bar
  detection follows the renderer (`x band || y not band`), so time-x lines and bars stack on y
  (`v2_stack_continuous` tests).
- Smoothing quality review (recorded 2026-12-28 from visual review): PCHIP curvature maxima sit
  at knots for the trend-line series, but interior maxima appear on steep/non-uniform segments,
  which reads as an unnatural bend between samples. Replaced the PCHIP/curvature-relaxation
  scheme with AntV G2 v5's chosen algorithms (G2 `shape/line/smooth.ts`): cartesian lines use
  Steffen monotone cubic Hermite (d3-shape `curveMonotoneX`; `monotone_tangents` implements
  d3's `slope3`/`slope2`), and polar lines use centripetal Catmull-Rom (d3-shape
  `curveCatmullRomClosed`; `catmull_rom_smooth`), both densified at 8 steps per segment.
  Shape preservation/endpoints/linear exactness remain tested; polar radar now smooths too.

No v1 migration shims; `theta`, `area` and the legacy `series_colors`/`sequential_colors`
palette arrays are deleted. `Style.color_scheme` is the only colour source (defaulting to Morandi
when omitted in JSON). ADR 0110 records the v2 grammar, colour, table/workspace and overlay
decisions.


## Core / browser binding split — implemented 2026-12-29

Plan: ADR 0113 (core and browser binding layers). **Proposed; implementation not started.** No FoF wire or grammar change.

- [x] Add `crates/fof-web`: Canvas2D scene painter/path tracing, CSS colour resolution, text measurement/font selection, DPR/resize helpers, pointer/wheel/keyboard event interpretation, hit-test/event mapping, transition timer hooks; depends on `fof` + `web-sys`/`js-sys`, no JS/Addon contract.
- [x] Keep `crates/fof` platform-independent (no `web-sys`/`wasm-bindgen`/DOM/host vocabulary); move Canvas2D/input code out of `crates/fof-wasm` into `fof-web`; after fluxen native Chart passes parity, delete `crates/fof-wasm` (JS/Addon exports and release package); no FoF Addon remains.
- [x] Parity reference: if the old `fof-wasm` artifact is rebuilt for comparison, strip its 1,133,585-byte `name` section (3,389,559 → 2,255,965 B raw, gzip 794,992 → 688,909 B) and record event/pixel parity before deletion.
- [x] Tests/docs: parity of old `fof-wasm` Addon behavior against native Chart and new `fof-web` unit tests; update FoF README/llms/docs carrier notes; fluxen native Chart (fluxen ADR 0112) consumes `fof` + `fof-web` without `fof-wasm`, and fluxen deletes its FoF Addon while keeping the generic Addon host for other modules.
