# FoF — Form of Figures

> **Languages:** English (primary) · [中文](README.zh-CN.md)
>
> **AI guide:** [llms.txt](llms.txt) · [llms.zh-CN.md](llms.zh-CN.md)

FoF is a standalone Rust data-visualization library: data plus a declarative, typed spec in, a figure out. It is designed LLM-first, around a wide, orthogonal, complete external interface. The name is an X-o-X homage to Wilkinson's *Grammar of Graphics* (GoG): GoG is the grammar that assembles graphics, FoF is the form a figure takes.

## Why build a new library instead of using an existing one

Existing chart libraries are optimized for a human writing code against a friendly API. Their external interface is roughly "spec in, pixels out, plus a callback": scales, ticks, mark geometry, hit testing, hover and selection state, the render target and time stay private. A preset chart type (`bar`, `line`, `pie`) hides the composition of marks, channels, scales and coordinates, and the spec evolves around what the library's options expose rather than around what a caller can address and inspect.

That interface shape produces predictable failures, measured in fluxen's chart module (`g2chart`, fluxen ADR 0051 and ADR 0053): an options-patch API with no replace-state (a deleted key persists), a legend rebuilt in HTML because the library's legend is a canvas scene, series inferred from the count of values in a colour channel, grouping transforms scoped to layers, and a module keeping a second state model. Those are not bugs of one library; they follow from "spec in, pixels out".

AI changes the economics. The cost of glue collapses, and what becomes scarce is a model whose every axis can be read and written from outside — one model, many carriers, everything observable and injectable. An agent, a test or an editor must be able to ask "what was drawn" without pixels, drive reader state without simulated clicks, and swap the render target without rewriting the spec. A library whose computed model is private cannot give that; a host either gives up addressability or grows a second state model.

Reusing an existing engine was not blocked by missing breadth: the closed surface actually used in fluxen (four marks, three coordinates) left most of G2's breadth unused. What was missing was addressability, a typed spec with a schema and loud validation, and state as data. Own the model, borrow the low-level pixel and text kernels, and the result is smaller and more complete than wrapping an engine whose model is foreign.

FoF is therefore not a preset chart library, not a 3D/force-graph/GIS renderer, and not a rework of fluxen's `g2chart` module (that module stays untouched and usable; integration comes later through a thin wasm Addon module).

## Grammar of Graphics, and where FoF departs

Wilkinson's *Grammar of Graphics* treats a graphic not as a chart type but as a composition of orthogonal parts: a data table, variables mapped to visual channels (x, y, colour, size, shape), scales mapping data domains to screen ranges, geometric marks, transforms computed on the data, coordinates, and facets. Its advantage for machines — and for LLMs in particular — is that the author states only the semantic mapping (which field goes to which channel) while the engine derives domains, ticks and screen geometry from the data. Vega-Lite and AntV G2 share the same idea, which is where models have seen it.

GoG is the inspiration, not law. FoF departs in four places:

1. **State is a value.** The renderer input is a complete state (spec, data, reader state), never a patch or merge tree. An update replaces the state; the engine diffs internally, so a deleted key cannot persist.
2. **Series are explicit.** A series grouping/identity is declared, never inferred from how many values a colour channel happens to carry. Legend entries, colours, selection and event identity hang on that first-class object.
3. **Presentation axes and interactivity are data in the spec.** Which coordinates, marks and stacking arrangements the reader may switch, and whether marks are selectable or brushable, are declared; the engine ships no such defaults. The control surface is exported as data too, so a host can draw it in HTML with its own style tokens or inside the canvas.
4. **No hidden data-dependent defaults.** Anything the engine derives is either fixed by a rule in the contract or reported in the readout — no auto-legend, no auto-tooltip, no "helpful" behaviour the spec did not ask for.

The vocabulary follows the same stance: marks are the common-sense words (`bar`, `line`, `point`, `text`), not GoG literals (`interval`…); `area` is a `line` display style (`line.fill`), not a mark; channels are `x`, `y`, `color`, `size`, `shape`, `text`; scales are `linear`, `log`, `sqrt`, `time`, `band`, `point`; coordinates are `cartesian`, `polar`; transforms are a closed typed set (data transforms such as `filter`, `sort`, `aggregate`, `bin` and `window`, plus axis-layout operations `stack`/`dodge` and visual `line.smooth`). v2 (ADR 0110) centres this on orthogonal axes: scale transforms (`sqrt`), category-axis layout (`axis_layout.category_weights`/`unit_extent`), display styles (`line.fill`/`smooth`/`closed`), one OKLCH `ColorScheme` (the v1 palette arrays are removed; `Style.color_scheme` defaults to Morandi), a linked `TableModel`/`WorkspaceState`, and overlay/tooltip guide primitives. Facets and small multiples are layout composition of several figures, not a grammar feature at first.

## The external interface: eight seams, three pure functions

FoF exposes eight seams, each a pure data contract: spec in; data in (rows by id, deltas rather than full resends); state in/out (selection, hover, hidden series, overrides, coordinate, stack mode, brush range); events out carrying data identity and pointer context; scene/introspection out (scales, domains, ticks, every mark's geometry, data↔pixel mapping, hit-test queries, draw readout); paint out (scene → paint list → canvas 2D, SVG or PNG, fonts and text measurement supplied by the host); style/theme in (tokens and fonts, no colour literals in the core); time in (transitions driven by data and an injectable clock).

The model is three pure functions, all callable from outside:

    scene  = f(spec, data, reader_state)
    pixels = g(scene, backend)
    events = h(scene, pointer, reader_state)

Orthogonality: data, encoding, scale, mark, coordinate, transform, layout, presentation axes and interaction each change independently; every combination either works or is rejected with a reason, never silently ignored. Completeness: every input that can change the picture lives inside these seams; no state hides in closures.

## Carriers and kernels

The core works on typed Rust values and stays `serde_json`-free. acc is the preferred wire carrier and is enabled by default (`acc-carrier`): the closed spec and reader state use the schema-driven typed layer (`AccWire`), and `Data` is a schema-bearing, row-wise `TypedRecords` batch whose header carries the field names and column types once. JSON text is an optional carrier behind FoF's own `json` feature — the LLM-facing form, examples, golden tests and schema — and serializes `Data` in a compact columnar shape instead of one object per row. The JSON Schema is generated from the same type declaration.

FoF owns the model — scale and tick algorithms, layout, mark geometry, hit testing, the state machine, the scene graph, the schema. It borrows low-level kernels: `kurbo`/`peniko` for paths and colour, `tiny-skia` for CPU rasterization, `ab_glyph` for glyph rasterization (and `cosmic-text` later if complex shaping is needed), `image`/`png` for PNG output. Fonts and text measurement enter through the paint seam so headless and server rendering work.

## Drawing a figure

FoF turns a typed spec, its data and a reader state into a scene, then paints that scene through a carrier. The core call is `scene = f(spec, data, reader_state)`; `pixels = g(scene, backend)` and `events = h(scene, pointer, reader_state)` cover the other two pure seams. The spec is validated before rendering and reports diagnostics with paths. A minimal JSON spec:

```json
{
  "coordinate": "cartesian",
  "mark": "bar",
  "encoding": {
    "x": { "field": "month", "scale": "band" },
    "y": { "field": "sales", "scale": "linear" }
  },
  "data": {
    "ids": ["r1", "r2"],
    "columns": {
      "month": ["Jan", "Feb"],
      "sales": [12, 18]
    }
  }
}
```

JSON data is columnar: `ids` fixes the row order and each `columns[field]` array is parallel to it; field names appear once per column instead of once per row, which is smaller on the wire. Absent cells use `null` placeholders and are listed in an optional `missing` map (`column -> row indices`), so absent values stay distinct from explicit nulls; the decoder still accepts the legacy `{ "rows": [...] }` shape as migration input. `DataDelta` uses the same columnar object for `append`/`update` while `remove` stays a row-id list. In acc the same data is a row-wise `TypedRecords` batch whose schema header is `struct { id: str, fields: struct { <column>: <type>, ... } }`: row ids stay outside the field namespace (so a data field may itself be named `id`), column names and types are written once, and rows are positional struct documents with no per-cell names or type tags. Uniform scalar columns use `bool`/`i64`/`u64`/`f64`/`str`; mixed numeric columns coerce to `f64`, while non-numeric mixes or explicit-null columns fall back to `variant`, and missing cells make the field optional. acc is the preferred runtime carrier; JSON stays available as the optional `json` feature.

A figure is assembled from orthogonal parts, not a chart-type enum:

- **Coordinates**: only `cartesian` (x to horizontal, y to vertical) and `polar` (x to angle clockwise from top, y to radius). Axis role flips and orientation are axis options, not new coordinates.
- **Marks**: `bar`, `line`, `point`, `text`. `line` draws a stroke path; its display styles are `line.fill` (area fill, always translucent at 30% alpha with the full-colour stroke on top), `line.smooth` (default true: Steffen monotone cubic in cartesian, centripetal Catmull-Rom in polar) and `line.closed`. There is no `area` mark; `rect` and `rule` are not 2D marks either (heatmaps are 3D data marks; thresholds are annotations).
- **Axes and scales**: continuous scales `linear`, `log`, `sqrt`, `time`; category scales `band` and `point`. `axis_layout` carries weighted category bands (`category_weights`), unit radial extent (`unit_extent`), band gaps (`band_occupancy`), explicit category intervals and `flip` (swap channels to get horizontal bars without rewriting the encoding). Pie, rose, radar, donut and horizontal bars are compositions of polar/cartesian axes, weighted/unit axes, stack/dodge and the four marks.
- **Transforms**: a closed set of data transforms run in order before encoding (`filter`, `sort`, `aggregate`, `bin`, `fold`, `window`, cumulative operations, `normalize`, `rank`, `zscore`, and others). `stack` and `dodge` are axis-layout operations rather than data transforms and are mutually exclusive on one axis. Statistical smoothing is a transform; visual smoothing is `line.smooth`.
- **Presentation and interaction are data**: `series` declares grouping explicitly; `presentation` declares the coordinates, marks and stack modes the reader may switch; `interaction` declares select, hover, brush and tooltip. Initial choices are recommendations: the reader can try other combinations, and incompatible reader-only choices fall back to a drawable mark instead of being rejected as invalid data.
- **Fill and stroke** are universal surface options (`ReaderState.fill`/`stroke`, `WorkspaceAction::SetFill`/`SetStroke`, `ChartControls.fill`/`stroke`) with mark defaults: bar, point and text fill by default; line strokes by default; bar and line support an optional stroke; line fill is the optional area style. The Addon puts them in one `surface` pill group for the current mark.
- **Outputs**: `build_scene_with` produces the scene with marks, scales, ticks, axes, controls, legends, hit testing, accessible table and data-to-pixel mapping. Rust backends emit SVG or PNG; `fof-wasm` mounts a canvas 2D figure in the browser, and `fof-leptos` provides a thin signal adapter. `examples/` holds JSON cases; `examples/gallery/` is the YAML fixed-layout gallery with runnable pages (bar, line, polar, radar, donut, aggregate and linked-table cases). See [examples/gallery/README.md](examples/gallery/README.md) to run it.

## Data transforms

A `transforms` list is evaluated in order before encoding:

- **Filter predicates**: `compare` (`eq`/`ne`/`lt`/`le`/`gt`/`ge`), `in`, `like` (with `ignore_case`), `between`, `is_null`, `not_null`, and boolean `and`/`or`/`not` combinations.
- **Aggregates and windows**: `aggregate` with `group_by`, plus rolling `window` (size, alignment, grouping) using sum, mean, min, max, median, quantile, variance/std_dev, count, count_distinct, first/last, range, product and mode; `smooth` is a per-series/group transform.
- **Sequence and cumulative**: `cumsum`, `cummax`, `cummin`, `cumprod`, `diff`, `lag`, `ewma`, `zscore`, `percent` and `normalize`, all with optional group partitions.
- **Reshape and ranking**: `bin`, `fold` (wide to long), `rank`, `top_n`, `sample`, `limit` (with offset), `reverse`.
- **Numeric and cleanup**: `log`, `exp`, `round`, `clamp`, `fill`, `drop_null`.
- **Table projection**: `rename`, `select`, `drop`.
- **Layout**: `stack` and `dodge` are axis layout operations; `smooth` is statistical smoothing while `line.smooth` is visual-only path smoothing.

## Colour

Colour has one source: the OKLCH `ColorScheme` carried as `Style.color_scheme` (defaulting to the Morandi-like low-chroma, mid-lightness scheme when omitted). The legacy `series_colors` and `sequential_colors` palette arrays are removed. A scheme contains global lightness, chroma and non-wrapping `hue_range`; a category role override; continuous data-colour endpoints (`data.low`/`data.high`); `overrides`; and `highlight` lightness/chroma deltas for hover, focus and selected.

- Category colours are generated, not enumerated: categories sort deterministically, take slots in the smallest `2^n` capacity, are placed by a fixed-seed hash with linear probing, and use slot-centre hues inside the hue interval. They stay stable while the category set fits the same capacity; doubling capacity may recolour automatic categories (accepted trade-off). Explicit `overrides` pin a category colour and bypass hashing and lightness/chroma limits.
- Continuous data colours interpolate `low` to `high` in OKLCH, reduce chroma only to gamut-map to sRGB, and preserve alpha.
- Highlight colours (hover, focus, selected) are derived from the base OKLCH colour by configured lightness/chroma deltas; explicit style highlight tokens still win.
- Legend swatches, marks and host overlays use the same resolved colour. Discrete colour channels get discrete legend entries even without a declared `series`; continuous colour exposes `ColorLegend` data.
- `WorkspaceState.color_scheme` is shared by the chart, controls and legend; `SetColorScheme`, `SetColorOverride` and `SetColorParams` update it and `chart_style` applies it to the chart. The browser Addon's category picker uses the fluxen-style OKLCH field (swatch plus `oklch(L C H)` literal expanding to L/C/H sliders and numeric boxes); host code converts to FoF's sRGB `Color` token at the boundary.

## Style tokens

`Style` is the host-controlled theme value: font family/size, text/axis/grid/background colours, axis/stroke/grid widths, tick length and label gap, point radius and `size` channel range, donut hole, selection/hover/focus highlight colours, plus the OKLCH `ColorScheme`. `View` (width, height and `Margin` top/right/bottom/left) and fonts enter through the paint seam; the core holds no font files or system lookups. The Addon maps CSS tokens (`--fg`, `--bg`, `--primary`, `--border-color`, ...) into this style, and `Style` round-trips through the JSON carrier with `style_to_json` / `style_from_json`.

## Dynamic adjustment and interaction

State is a value. An update replaces a complete `ReaderState` or `WorkspaceState` (or reduces a `WorkspaceAction`); there is no options-patch tree, so removed keys cannot persist. The engine diffs internally and returns a fresh scene and control readout. `ReaderState` covers coordinate, mark, stack, hidden series, per-series colour overrides, fill/stroke, zoom, selection, hover, brush and keyboard focus. `controls` / `ChartControls` report the available switches, current values, legends and colour legend so a host can draw controls in HTML or bind them to the same state.

- **Built-in browser controls**: every Addon chart mounts the settings panel behind a gear at the top-right corner (series legend top-left in an expanded top margin). The panel slides from the right and groups universal coordinate/mark/stack and fill/stroke switches, OKLCH lightness/chroma, category colour pickers and legend toggles; clicking outside, losing focus or pressing Escape closes it. Control, legend and category changes cross-fade the canvas over about 220 ms (skipped under reduced motion).
- **Events**: `events: "deterministic"` (default) publishes discrete events — select/activate, focus, committed brush, legend_toggle, control and table events — and one `hover` per entered row; `events: "all"` forwards every raw wasm event including per-move hover coordinates and brush previews; `off` disables host events. Hover, leave and table_hover are trailing-debounced by default (100 ms, `options.hover_debounce_ms`; row dedupe keeps one event per entered row; `0` disables); click and keyboard events are never delayed.
- **Zoom**: hovering a continuous cartesian axis highlights it; the wheel zooms that axis around the pointer's data value in transformed scale space (linear, log, sqrt and time all keep the anchor value fixed); double-click resets the hovered axis. Zoom lives in `ReaderState.zoom` / `WorkspaceState.zoom` (`AxisZoom`, `SetZoom`) and emits a `zoom` event; marks are clipped to the plot rectangle only while a zoom is active.
- **Transitions**: charts animate data changes through row-driven `Transition`/`TransitionTiming`/`Easing` with a caller-supplied clock (`Transition::at(elapsed_ms)`), including entering/exiting rows and per-field baselines; `Transition::from_delta` wraps row deltas; `MorphTransition` morphs geometry across different specs. `fof-wasm` exposes `transition_*`/`morph_transition_*` plus `playTransition` in JS with promise, cancel, timeout and force-finish; other mutations cancel an active transition and transitions emit no events.
- **Guides and tooltips**: tooltips target guide objects rather than marks: cartesian line/point guides span the plot with hollow intersection dots and cross-series comparison entries; bar guides extend the top edge with an OKLCH highlight on the hovered block; polar guides use radial category guides or concentric rings. `TooltipLayout` carries guide geometry and comparison data for host-rendered overlays, and `OverlaySlot`/`OverlayEvent` let hosts mount external content at data anchors.

## Linked tables and workspaces

A table is a sibling view over the same dataset, not a chart mark or coordinate. `WorkspaceState` owns the shared data, `shared_filter`, `selection`, `hover`, `focus`, `color_scheme`, shared presentation overrides (coordinate, mark, stack, fill/stroke, brush, hidden series, zoom), table-local `TableViewState` and `table_page_scope`. `TableModel`/`TableViewState` derive column projection/order, sort, paging and local filter from that shared state; `TableQuery`, `RowPage` and the `TableSource` trait provide the server-side paging seam, with in-memory `Data` implementing the same local semantics.

- Shared operations propagate to both views: shared filters, selection/hover/focus keyed by row id (selection survives paging), cell edits (`EditCell`) write to the shared dataset and are observed by chart and table, and `ApplyDelta`/`SetData` update the dataset atomically while pruning deleted selections.
- Table sort, projection and paging are view-local by default: sorting the table does not reorder a line path and paging does not truncate the chart. Setting `table_page_scope` (`SetTablePageScope`) explicitly restricts the chart to the current table page.
- `WorkspaceState::reduce(action)` returns the next state plus effects; helpers `chart_spec`, `chart_style`, `chart_reader_state`, `chart_scene`, `chart_view`, `overlay_slots`, `controls` and `table_controls` derive both views from the same state. `fof-leptos` wraps this as `WorkspaceSignal`; wasm exposes `workspace_reduce`, `workspace_table_model`, `workspace_chart_view`, `workspace_controls`, `workspace_table_controls` and `table_model`.
- In the browser Addon, `options.table` enables the table display mode with sortable headers, a cross-column local filter (numeric values compare by equality), page-size selection, column visibility, inline cell editing, row hover/selection/page events and a page-scope toggle. A case can render a table and a companion chart above it; table filter/paging/page-scope/selection/hover/edit events and chart hover/selection flow through the shared workspace (see the `trend-table` gallery case).

## Accessibility and static exports

`AccessibleTable` is a pure readout of the current scene and interaction state: columns, rows, row ids, selection/hover/focus flags, summary and scalar labels. Hosts can render it as an assistive table or export it with `to_csv`, `to_markdown` and `to_html` (escaping included), and wasm exposes `accessible_table`, `csv`, `markdown` and `html`. Keyboard navigation uses the same state model: `key` events move focus and selection through rows, and `ReaderState.focus` is observable through controls, scene readout and accessible table. Static outputs are `to_svg` / `to_svg_with_legend` / `to_svg_with_legend_wrapped` and, behind the `png` feature, `to_png` / `to_png_scaled` plus legend-wrapped variants; PNG text uses font data supplied by the caller, so headless rendering needs no system fonts.

## Linked figures and small multiples

Cross-chart linkage uses `LinkSlot { fields, tuples }`: `link_slot_from_selection` extracts a slot from selected rows, `linked_rows` resolves matching row ids in another scene and `state_with_link` applies a slot to reader state. Slots carry multi-field tuples, not just one key, and cross `link_slot_to_json` / `link_slot_from_json` as strict JSON; wasm exposes `link_slot`, `link_slot_text`, `link_parse`, `link_rows` and `apply_link` for host-driven linked charts. `small_multiples(spec, data, state, facet_field, view, GridLayout { columns, gap }, style)` splits rows by a facet field into `Panel`s and returns a `Composition` whose elements and mark geometries are translated into one grid; this is composition of separate scenes, not a new chart type.

## Validation, schema and diagnostics

`validate(&Spec)` returns `ValidationErrors` made of `Diagnostic { path, code, message }`; paths are human-readable locations such as `data.rows[0].fields.sales` or `encoding.y.field`, and `Code` is a stable `snake_case` vocabulary covering empty/duplicate row ids, non-map/non-scalar row fields, non-finite numbers, unknown/missing/null fields, scale compatibility, transform requirements and interaction constraints. The wasm `validate` export returns the same diagnostics as JSON. Behind the optional `schema` feature, `spec_schema()` and `state_schema()` export JSON Schema for the closed grammar and reader state (also exposed through wasm); the `acc_json_spec` bridge describes the columnar JSON shape for hosts using acc's direct JSON text converters.

## Browser Addon and wasm surface

The browser module follows the Addon contract `mount(el, data, host, options) -> ctx`, `update(ctx, data)`, `apply(ctx, delta)`, `resize(ctx, w, h)` and `unmount(ctx)`. Beyond rendering, `fof-wasm` exports hit testing (`mark_hit`, `mark_hits`, `axis_hit`, `legend_hit`, `legend_hit_wrapped`, `legend_click`, `legend_click_wrapped`), data-to-pixel and pixel-to-data queries (`pixel_at_value`, `value_at_pixel`, `pixel_at_label`, `polar_pixel_at`, `polar_pixel_at_label`, `label_at_pixel`), introspection (`scene_json`, `state_json`, `color_legend`, `context_controls`, `overlay_slots`, `tooltip`), transitions (`transition_start`, `transition_delta`, `morph_transition_start`, `transition_at`, `transition_cancel` plus `playTransition` in JS), static exports (`svg`, `png`, `png_scaled`, `markdown`, `html`, `csv`), table/workspace views and the link helpers above. The event publication levels (`off`, `deterministic`, `all`) and hover debounce are configured on the Addon mount.

## Status and history

FoF 0.2.0 is the first tagged release; the v2 grammar and workspace model are the current main line. The milestone-by-milestone update history is in [HISTORY.md](HISTORY.md); the active ledgers are [PLAN.md](PLAN.md) and [PLAN-v2.md](PLAN-v2.md), and architecture decisions are under [docs/decisions/](docs/decisions/). Examples live in [examples/](examples/) and the fixed-layout acc gallery in [examples/gallery/](examples/gallery/); the core crate is `crates/fof`.
