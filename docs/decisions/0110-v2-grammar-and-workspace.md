# 0110 — v2 grammar, colour scheme, table/workspace and overlay primitives

- Status: Accepted
- Date: 2026-12-27

## Context

The v1 grammar had grown chart-specific renderers: `theta` was a coordinate special case,
`area` was a separate mark, colour palettes lived in `Style.series_colors`/`sequential_colors`,
and a table view had no shared model with the chart. The v2 branch re-centres the engine on
orthogonal axes and display styles while keeping the v1 pure `scene = f(spec, data, state)`
contract:

- only two coordinates remain: `cartesian` and `polar`;
- `area` is a `line` display style (`line.fill`), with `line.smooth` defaulting to true
  (monotone PCHIP interpolation that does not overshoot, falling back to straight segments when
  x is not strictly increasing) and `line.closed`;
- numeric position axes support a `sqrt` scale for area-proportional radius encoding
  (rose/polar bars included);
- polar radial values may be negative: the domain includes zero, so zero becomes an inner/outer
  ring instead of rejecting the chart;
- a global OKLCH `ColorScheme` (`Style.color_scheme`) generates deterministic category colours
  (`2^n` hue slots + fixed-seed FNV-1a + linear probing, explicit `overrides` as pins), continuous
  data colours and hover/focus/selected highlight variants by changing OKLCH L/C; the
  `WorkspaceState` holds the shared `color_scheme`, updated via `SetColorScheme` and applied to a
  chart style through `chart_style`;
- category bands can be weighted by a numeric field (`axis_layout.category_weights`), and polar
  bars can use a unit/full radial extent (`axis_layout.unit_extent`) — together these express
  pie B and donut rings without a dedicated pie chart type;
- a table is a view model next to the scene: `TableModel`/`TableViewState` project, sort, page
  and locally filter the same data; `WorkspaceState` combines shared data/filter/selection/
  hover/focus with table-local state behind an `Action -> State + Effects` reducer; table sorting
  never reorders the chart path unless explicit page scope (`SetTablePageScope`) restricts the
  chart to the current page; atomic `ApplyDelta` row deltas update both views and prune deleted
  selections, shared presentation/brush/legend state feeds `chart_reader_state`, and
  `TableSource`/`RowPage` provide the server-side paging seam;
- external hosts get `OverlaySlot`/`OverlayEvent` anchors (including `mark_overlay_slots(&Scene)`,
  which fills `data_anchor` from numeric x/y fields when present) so DOM/Leptos/fluxen components
  can be mounted at data positions; continuous/category
  data↔pixel mapping works in polar coordinates too (`polar_pixel_at`/`polar_pixel_at_label` with
  normalised angle/radius fractions); overlay events return through
  `WorkspaceAction::OverlayEvent` and update the same selection/hover/focus state;
- chart-embedded control descriptors (`ChartControls`: coordinate/mark/stack pill switches, OKLCH
  lightness/chroma sliders, category colour pins, legend visibility) are derived from the shared
  workspace state on each read, so hosts never keep a parallel palette or presentation copy;
  external action changes update the next control snapshot (`ChartControls::for_spec` and wasm
  `chart_controls` expose the same descriptors for a standalone spec/reader/style mount), and
  select option lists expose the universal coordinate/mark/stack vocabulary (the spec's own
  choice is only the initial recommendation; a reader choice that cannot be drawn falls back to
  a compatible mark instead of being rejected); every chart carries the settings panel, while
  `TableControls` provides the
  table-side counterpart (column visibility/sort indicators, paging, page-size options and local
  filter) derived from the table view state;
- chart tooltips target a guide object rather than the mark stroke: cartesian line/point hovers
  use a vertical x-category guide spanning the plot with hollow intersection dots and a
  cross-series comparison list; cartesian bars extend their top edge horizontally while the
  hovered block uses OKLCH L/C highlight; bar top edges and polar outer rings participate in
  guide hit testing so the guide still triggers near their extension; polar lines use a radial
  category guide with intersection dots and comparison; polar bars use a concentric ring at the
  bar's outer radius.
  `TooltipLayout.guide` (`GuideShape`), `guide.points` and `TooltipLayout.comparison` carry the
  geometry/data for the host to render, with guide points and comparison entries also carrying
  the legend swatch colour when available and labelling by the discrete colour channel when no
  `series` is declared. Cartesian guides snap to the nearest category across the
  plot and polar guides to the nearest angular category inside the radius; line intersection
  points follow the rendered mark geometry (including smooth paths) rather than raw scale values.

## Decision

Keep the v1 pure-function model and carrier seams. Add v2 modules (`axis`, `curve`, `color`,
`table`, `workspace`, `overlay`) and wire their semantics into `Spec`/`Style`/`Scene`/wasm
incrementally on the `v2` branch. `theta` and `area` are removed rather than deprecated; old
specs using them are rejected. `Style.color_scheme` is a required field whose JSON default is the
Morandi scheme, and it is the sole source of fills, legends, continuous colours and interaction
highlights; the legacy `series_colors`/`sequential_colors` arrays are removed, while explicit
style highlight tokens still win. Discrete colour channels also emit legend entries without a
declared `series`, and `hidden_series` can hide those colour categories by filtering rows on their
discrete colour value.

## Consequences

- Charts are expressed as combinations (axes + scale/layout modifiers + mark display styles +
  coordinate) rather than per-chart renderers.
- Category colours are stable under insertion of new categories except when the slot capacity
  doubles (accepted re-colouring).
- Pie/rose/radar/horizontal bars are compositions; no new `Mark` or `Coordinate` variants.
- v1 tests that depended on `theta`/`area` were migrated to `polar`/`line.fill`; a `color_scheme`
  path is covered by `tests/v2_color_scene.rs`, `v2_axis.rs`, `v2_line_style.rs`, `v2_scale.rs`,
  `v2_pie.rs`, `v2_workspace.rs`, `v2_overlay.rs` and `v2_tooltip_guide.rs`.
