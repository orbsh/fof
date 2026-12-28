# FoF — Form of Figures

> **Languages:** English (primary) · [中文](README.zh-CN.md)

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

The vocabulary follows the same stance: marks are the common-sense words (`bar`, `line`, `point`, `text`), not GoG literals (`interval`…); `area` is a `line` display style (`line.fill`), not a mark; channels are `x`, `y`, `color`, `size`, `shape`, `text`; scales are `linear`, `log`, `sqrt`, `time`, `band`, `point`; coordinates are `cartesian`, `polar`; transforms are a closed small set (`filter`, `sort`, `aggregate`, plus layout-class `stack`, `dodge`, `smooth`). v2 (ADR 0110) centres this on orthogonal axes: scale transforms (`sqrt`), category-axis layout (`axis_layout.category_weights`/`unit_extent`), display styles (`line.fill`/`smooth`/`closed`), one OKLCH `ColorScheme` (the v1 palette arrays are removed; `Style.color_scheme` defaults to Morandi), a linked `TableModel`/`WorkspaceState`, and overlay/tooltip guide primitives. Facets and small multiples are layout composition of several figures, not a grammar feature at first.

## The external interface: eight seams, three pure functions

FoF exposes eight seams, each a pure data contract: spec in; data in (rows by id, deltas rather than full resends); state in/out (selection, hover, hidden series, overrides, coordinate, stack mode, brush range); events out carrying data identity and pointer context; scene/introspection out (scales, domains, ticks, every mark's geometry, data↔pixel mapping, hit-test queries, draw readout); paint out (scene → paint list → canvas 2D, SVG or PNG, fonts and text measurement supplied by the host); style/theme in (tokens and fonts, no colour literals in the core); time in (transitions driven by data and an injectable clock).

The model is three pure functions, all callable from outside:

    scene  = f(spec, data, reader_state)
    pixels = g(scene, backend)
    events = h(scene, pointer, reader_state)

Orthogonality: data, encoding, scale, mark, coordinate, transform, layout, presentation axes and interaction each change independently; every combination either works or is rejected with a reason, never silently ignored. Completeness: every input that can change the picture lives inside these seams; no state hides in closures.

## Carriers and kernels

The core works on typed Rust values and stays `serde_json`-free. JSON text is a first-class carrier — the LLM-facing form, examples, golden tests and schema — behind FoF's own optional `json` feature. The acc binary carrier is optional (`acc-carrier`) and maps to the two kinds of data: the closed spec uses a schema-driven typed layer (`AccWire`), open row records use the self-describing value layer. The JSON Schema is generated from the same type declaration.

FoF owns the model — scale and tick algorithms, layout, mark geometry, hit testing, the state machine, the scene graph, the schema. It borrows low-level kernels: `kurbo`/`peniko` for paths and colour, `tiny-skia` for CPU rasterization, `ab_glyph` for glyph rasterization (and `cosmic-text` later if complex shaping is needed), `image`/`png` for PNG output. Fonts and text measurement enter through the paint seam so headless and server rendering work.

## Current state

The project is in its founding phase; the ledger is [PLAN.md](PLAN.md) and the decisions are split out under [docs/decisions/](docs/decisions/).

- M1 landed: the typed spec (inline `data.rows`; marks `bar`/`line`/`area`/`point`; cartesian; `linear`/`band`/`point` scales; the closed transform set; explicit series), validation diagnostics with paths, and JSON Schema export behind the `schema` feature (ADR 0007).
- M2 landed: transform evaluation (`filter`, `sort`, `aggregate`), scales and ticks, axes and labels, mark geometry, the scene graph with scale/axis/mark readouts, the SVG backend and the PNG backend (`tiny-skia` + `ab_glyph`, feature `png`; `to_png(scene, font_bytes)`) (ADR 0008). `shape` and continuous colour scales were refused until M7 (ADR 0013); `stack` is handled as layout state in M3.
- M3 landed: atomic row deltas by id (`DataDelta` append/update/remove), `Presentation` declarations on the spec (coordinates, marks, stack modes the reader may switch), `ReaderState` (coordinate, mark, stack, hidden series, per-series colour overrides) and the canonical `build_scene_with(spec, data, state, view, style)`; the scene exports a `controls` readout (available switches, current choices, legend entries); vertical/horizontal bar stacking (ADR 0009).
- M4 landed: `interaction` declarations on the spec (select single/multi, hover, linear brush axis), `ReaderState` selection/hover/brush with the prune-to-data rule, scene hit testing (`hit_test`/`hit_test_all`) and linear data↔pixel mapping, `events(scene, pointer, state)` producing row-identity events for hover/leave/click/brush, selected/hovered mark flags and optional highlight style tokens (ADR 0010).
- M5 landed: `crates/fof-wasm` as the wasm carrier and canvas 2D backend (`mount`/`apply`/`update`/`resize`/`unmount`, DPR-aware canvas painting of the paint list, pointer wiring through `events`, `host.send` uplink) and the thin fluxen Addon module (`assets/modules/fof`, example `34.fof.addon.yaml`); parity checked in headless Chromium over the bar, line-series and aggregate examples (ADR 0011).
- M6 landed: acc binary carrier (`acc-carrier`, `AccWire` frames with open rows in the acc value layer) and JSON text carrier (`json`); `theta`/`polar` coordinates (pie/rose bars, radial point/line/area, wedge geometry and hit testing); smooth moving average, dodging, stacked area and negative bar stacks; small-multiples composition with `to_svg`/`to_png` (ADR 0012).
- M7 landed: `log` scale (x/y/continuous colour, positive validation, power-of-ten ticks), continuous linear/log colour gradients over `Style.series_colors`, point `shape` channel (circle/square/triangle/diamond mapping exported as `Scene.shapes`), mixed per-series mark overrides with per-mark scale checks (ADR 0013).
- M8 landed: cartesian grid (`Style.grid_color`/`grid_width`), polar axes and grid chrome (outer ring, angular/radial ticks and labels, optional spokes/rings, `Scene.polar_axes` readout), theta `Style.donut_hole` ring compression (ADR 0014).
- M9 landed: `text` mark with the `text` channel (`Geometry::Text`) (ADR 0015); `rect`/`rule` were removed from the 2D mark vocabulary by ADR 0111 (heatmap waits for a 3D data mark; reference lines belong to annotations).
- M10 landed: `time` scale for UTC dates (ISO-8601 strings or epoch milliseconds; calendar hour/day/month/year ticks; `scale_requires_time` validation) (ADR 0016).
- M11 landed: explicit sequential palette token (`Style.sequential_colors`) and deterministic polar label collision handling (direction-aware anchors, outward/ray pushes, `PolarTick.label_at`/`label_anchor`) (ADR 0017).
- M12 landed: row-driven `Transition`/`TransitionTiming`/`Easing` with a caller-supplied clock (`Transition::at(elapsed_ms)`; numeric rows interpolated, duration 0 returns the target frame) (ADR 0018).
- M13 landed: cross-chart linkage via a local value slot (`LinkSlot`, `link_slot_from_selection`, `linked_rows`, `state_with_link`) (ADR 0019).
- M14 landed: transition entering/exiting rows (rows only in `to` grow numeric fields from zero; rows only in `from` shrink to zero and disappear at the target; target frame remains exact) (ADR 0020).
- M15 landed: wasm linkage binding in `fof-wasm` (`link_slot`, `link_rows`, `apply_link`; local slot JS shape `{ field, values }`/`null`; strict scalar parsing, atomic rebuild, no events; parity page third host) (ADR 0021).
- M16 landed: wasm transition binding in `fof-wasm` (`transition_start`, `transition_at -> bool`, `transition_cancel`; host clock, completion commits target, other mutations cancel, no events; parity page fourth host) (ADR 0022).
- M17 landed: multi-field linkage slots as key tuples (`LinkSlot { fields, tuples }`, `LinkSlot::single`, tuple-exact matching, wasm `link_slot(id, fields)` string/array + `{ fields, tuples }` shape; parity page multi-field case) (ADR 0023).
- M18 landed: JS transition timer wrapper (`crates/fof-wasm/js/transition.js`, `playTransition(wasm, ctx, payload, scheduler?)` with promise/cancel and injectable scheduler; parity page fake-scheduler checks) (ADR 0024).
- M19 landed: persistent linkage slot text (`link_slot_to_json`/`link_slot_from_json` strict `{ fields, tuples }`, `LinkSlot::validate`, wasm `link_slot_text`/`link_parse` and token acceptance in `link_rows`/`apply_link`; parity page token checks) (ADR 0025).
- M20 landed: per-field transition enter/exit baselines (`TransitionBaselines { enter, exit }`, `Transition::with_baselines`, wasm `transition_start` optional `baselines`; parity page baseline checks) (ADR 0026).
- M21 landed: `DataDelta` convenience wrapper for transitions (`Transition::from_delta`, wasm `transition_delta`, JS `playTransition` delta detection; parity delta checks) (ADR 0027).
- M22 landed: time-string interpolation in transitions (ISO time strings interpolate in UTC, canonical mid-frame strings, exact endpoints, offsets normalised; other non-numeric mismatches still refused) (ADR 0028).
- M23 landed: acc direct JSON text bridge (`acc_typed_from_descriptor`, `acc_typed_spec`, `acc_typed_state_spec` under `acc-carrier`; enums/tuples/value regions map to `Variant`; `tests/m23.rs` round trips through acc's direct JSON converters) (ADR 0029).
- M24 landed: automatic transition baselines from scene geometry (`TransitionBaselines::from_scene` uses continuous x/y/size domain minima for numeric fields; skips discrete scales and time strings) (ADR 0030).
- M25 landed: geometry path morphing primitive (`Geometry::morph` across Rect/Circle/Wedge/Text/Polyline/Polygon, arc-length resampling for differing point counts, cross-variant polygon morphing) (ADR 0031).
- M26 landed: cross-mark scene morphing (`Element::morph` and `Scene::morph` pair marks/elements, morph geometry and paint, adopt target metadata, refuse mismatched dimensions/counts) (ADR 0032).
- M27 landed: `MorphTransition` wrapper for different non-data specs (shared timing/easing helpers, exact endpoint frames, early morphability validation) (ADR 0033).
- M28 landed: fluxen container wasm build step (Dockerfile builds `fof-wasm` from pinned FoF commit `e945c69` with sha256-checked tarball and matching wasm-bindgen 0.2.130 CLI; deployed copies gitignored) (ADR 0034).
- M29 landed: wasm/JS binding for `MorphTransition` (`morph_transition_start` export; `transition_at`/`transition_cancel` drive both transition kinds; JS `playTransition` accepts `{ morph: true, ... }` and strips the marker; parity 90 checks) (ADR 0035).
- M30 landed: JS timer wrapper timeout/force-finish (`playTransition` `options.timeout_ms` and controller `finish()`; scheduler timeout pair or global fallback; all payload forms; parity 102 checks) (ADR 0036).
- M31 landed: in-progress brush drag preview (`PointerEvent::BrushPreview`/`Event::BrushPreview` live state and `brush_preview` wasm event; 4 px wasm drag threshold, release commits `brush`) (ADR 0037).
- M32 landed: tooltip declaration and layout (`interaction.tooltip { fields, title? }` validation; deterministic `tooltip_layout` metrics/placement/clamping; wasm `tooltip(ctx, row_id, x, y)` export; parity 106 checks) (ADR 0038).
- M33 landed: axis and legend hit testing (`Scene::hit_test_axis[_all]` labels/ticks/baselines; `Scene::legend_layout` + `Scene::hit_test_legend`; wasm `axis_hit`/`legend_layout`/`legend_hit`; parity 111 checks) (ADR 0039).
- M34 landed: keyboard navigation and accessible row focus (`ReaderState.focus`/`Controls.focus`; `Key`/`key_event` navigation and Enter/Space activation; wasm `key(ctx, key, extend)` with `focus`/`activate` events; parity 115 checks) (ADR 0040).
- M35 landed: scene snapshot JSON export (`Serialize` for scene/introspection types and plain scalar rows; `scene_to_json` behind `json`; wasm `scene_json(ctx)`; parity 118 checks) (ADR 0041).
- M36 landed: accessible data table readout (`AccessibleTable` / `Scene::accessible_table` columns/rows/row_ids/summary; wasm `accessible_table(ctx)`; parity 120 checks) (ADR 0042).
- M37 landed: `bin` data transform (`Transform::Bin { field, step, as }` lower bin edges into output field; validation codes; parity 122 checks) (ADR 0043).
- M38 landed: `fold` data transform (`Transform::Fold { fields, key, value }` wide-to-long rows with `row:field` ids and combined value profile; validation codes; parity 124 checks) (ADR 0044).
- M39 landed: `window` data transform (`Transform::Window { field, size, op, as }` per-series rolling sum/mean/min/max/count; validation codes; parity 126 checks) (ADR 0045).
- M40 landed: legend click toggle (`toggle_legend` hidden-series toggle + `LegendToggle` event; wasm `legend_click(ctx, ...)` + `legend_toggle` host event; parity 131 checks) (ADR 0046).
- M41 landed: wasm SVG export (`svg(ctx) -> string` over core `to_svg`, reflecting current state/style; escaping and parity 134 checks) (ADR 0047).
- M42 landed: focus highlight painting (`Style.focus_color` optional token, `MarkGeometry.focused`, selection > hover > focus precedence; parity 136 checks) (ADR 0048).
- M43 landed: `cumsum` data transform (`Transform::Cumsum { field, as }` per-series running sum; validation codes; parity 138 checks) (ADR 0049).
- M44 landed: wasm schema export (`spec_schema() -> string`, `state_schema() -> string` over core schemars; parity 140 checks) (ADR 0050).
- M45 landed: wasm PNG export (`png(ctx, fontData) -> Uint8Array` over core `to_png`, caller-supplied font bytes; parity 143 checks) (ADR 0051).
- M46 landed: wasm validation export (`validate(spec) -> { ok, diagnostics }` over core `validate`; parity 146 checks) (ADR 0052).
- M47 landed: `normalize` data transform (`Transform::Normalize { field, group_by, as }` group-sum shares; validation codes; parity 148 checks) (ADR 0053).
- M48 landed: `diff` data transform (`Transform::Diff { field, as }` per-series previous-row difference; validation codes; parity 150 checks) (ADR 0054).
- M49 landed: accessible table interaction state (`selected_row_ids`, `hovered_row_id`, `focused_row_id`, `hidden_series`; parity 153 checks) (ADR 0055).
- M50 landed: static legend painting (`Scene::legend_elements`, `to_svg_with_legend`, `to_png_with_legend`, wasm `svg_legend`/`png_legend`; parity 156 checks) (ADR 0056).
- M51 landed: `limit` data transform (`Transform::Limit { count }` keeps first rows after sort/filter; validation code `invalid_limit_count`; parity 158 checks) (ADR 0057).
- M52 landed: `rank` data transform (`Transform::Rank { field, order, group_by, as }` per-group ordinal ranks; validation codes; parity 160 checks) (ADR 0058).
- M53 landed: scaled PNG export (`Element::scaled`, `to_png_scaled`, `to_png_with_legend_scaled`, wasm `png_scaled`/`png_legend_scaled`; parity 163 checks) (ADR 0059).
- M54 landed: `median` aggregate/window op (`AggregateKind::Median` in `aggregate` and `window`; numeric validation; parity 165 checks) (ADR 0060).
- M55 landed: `lag` data transform (`Transform::Lag { field, offset, as }` per-series earlier-row value; validation codes; parity 167 checks) (ADR 0061).
- M56 landed: `first`/`last` aggregate and window ops (`AggregateKind::First`/`Last`, any scalar in aggregate and numeric trailing window edges; parity 169 checks) (ADR 0062).
- M57 landed: `variance`/`std_dev` aggregate and window ops (`AggregateKind::Variance`/`StdDev`, population denominator; parity 171 checks) (ADR 0063).
- M58 landed: `count_distinct` aggregate and window op (`AggregateKind::CountDistinct`, distinct scalar labels; window accepts non-numeric only for this op; parity 173 checks) (ADR 0064).
- M59 landed: wasm mark hit testing (`mark_hit` topmost / `mark_hits` draw-order export over core hit tests; parity 176 checks) (ADR 0065).
- M60 landed: continuous-scale pixel/value mapping (log/time support in core mapping methods; wasm `pixel_at_value`/`value_at_pixel` exports; parity 179 checks) (ADR 0066).
- M61 landed: discrete-scale category pixel mapping (band/point `pixel_at_label`/`label_at_pixel` in core and wasm; parity 182 checks) (ADR 0067).
- M62 landed: `rename` data transform (`Transform::Rename { from, to }`, schema propagation, validation codes; parity 184 checks) (ADR 0068).
- M63 landed: `window` alignment (`align`: trailing default / leading / centered on `Transform::Window`; parity 186 checks) (ADR 0069).
- M64 landed: `mode` aggregate and window op (`AggregateKind::Mode`, most frequent datum/value with earliest tie-breaking; parity 188 checks) (ADR 0070).
- M65 landed: `select` data transform (`Transform::Select { fields }`, schema projection, validation codes; parity 190 checks) (ADR 0071).
- M66 landed: wasm effective state export (`state_json(ctx)` returns current `ReaderState` JSON with defaults omitted; parity 193 checks) (ADR 0072).
- M67 landed: `drop` data transform (`Transform::Drop { fields }`, field removal, schema pruning, validation codes; parity 195 checks) (ADR 0073).
- M68 landed: wrapped horizontal legend layout (`legend_layout_wrapped`/`legend_elements_wrapped`/`hit_test_legend_wrapped`/`toggle_legend_wrapped` plus wasm `legend_*_wrapped` exports; parity 198 checks) (ADR 0074).
- M69 landed: `clamp` data transform (`Transform::Clamp { field, min, max, as }`, one/two-sided bounds, validation codes; parity 200 checks) (ADR 0075).
- M70 landed: `dedupe` data transform (`Transform::Dedupe { fields }`, first row per key tuple, validation codes; parity 202 checks) (ADR 0076).
- M71 landed: static exports with wrapped legend layout (`to_svg_with_legend_wrapped`/`to_png_with_legend_wrapped`/`to_png_with_legend_wrapped_scaled` plus wasm `svg_legend_wrapped`/`png_legend_wrapped`/`png_legend_wrapped_scaled`; parity 204 checks) (ADR 0077).
- M72 landed: `limit` row offset (`Transform::Limit { count, offset }` optional offset, validation unchanged; parity 206 checks) (ADR 0078).
- M73 landed: `fill` data transform (`Transform::Fill { field, value, as }` null/missing numeric fill, validation codes; parity 208 checks) (ADR 0079).
- M74 landed: accessible table CSV export (`AccessibleTable::to_csv`/`Scene::to_csv` and wasm `csv(ctx)` with RFC 4180 quoting; parity 210 checks) (ADR 0080).
- M75 landed: `drop_null` data transform (`Transform::DropNull { fields }`, drops null/missing rows, schema completion update; parity 212 checks) (ADR 0081).
- M76 landed: `reverse` data transform (`Transform::Reverse`, reverses current row order; parity 214 checks) (ADR 0082).
- M77 landed: `range` aggregate/window op (`AggregateKind::Range`, max minus min; parity 216 checks) (ADR 0083).
- M78 landed: null filter predicates (`Predicate::IsNull`/`NotNull`, boolean composition; parity 218 checks) (ADR 0084).
- M79 landed: `sample` data transform (`Transform::Sample { stride }`, deterministic stride downsampling; parity 220 checks) (ADR 0085).
- M80 landed: `product` aggregate/window op (`AggregateKind::Product`, multiplicative reduction; parity 222 checks) (ADR 0086).
- M81 landed: `cummax`/`cummin` running extrema transforms (`Transform::Cummax`/`Cummin`, per-series; parity 224 checks) (ADR 0087).
- M82 landed: `cumprod` running product transform (`Transform::Cumprod`, per-series; parity 226 checks) (ADR 0088).
- M83 landed: window `group_by` partitions (optional group_by fields combined with series; parity 228 checks) (ADR 0089).
- M84 landed: cumulative `group_by` partitions (cumsum/cumprod/cummax/cummin share partition and validation helpers; parity 230 checks) (ADR 0090).
- M85 landed: accessible table Markdown export (`AccessibleTable::to_markdown`/`Scene::to_markdown` and wasm `markdown(ctx)`; parity 232 checks) (ADR 0091).
- M86 landed: diff/lag explicit `group_by` partitions (optional group_by combined with series; parity 234 checks) (ADR 0092).
- M87 landed: `in` filter predicate (`Predicate::In`, scalar membership list; parity 236 checks) (ADR 0093).
- M88 landed: `like` filter predicate (`Predicate::Like`, anchored `*`/`?` wildcard strings; parity 238 checks) (ADR 0094).
- M89 landed: `smooth` explicit `group_by` partitions (optional group_by combined with series; parity 240 checks) (ADR 0095).
- M90 landed: `between` numeric range filter predicate (`Predicate::Between`, inclusive low/high; parity 242 checks) (ADR 0096).
- M91 landed: fluxen integration (Addon module complete token/data/update/event mapping with streaming `row_delta` example; Dockerfile pinned to FoF M90) (ADR 0097).
- M92 landed: `round` numeric transform (fixed decimal digits, in-place or separate output; parity 244 checks) (ADR 0098).
- M93 landed: `ewma` transform (exponential moving average with alpha and `group_by` partitions; parity 246 checks) (ADR 0099).
- M94 landed: `zscore` transform (per-group standardization; shared group_by duplicate validation; parity 248 checks) (ADR 0100).
- M95 landed: `like` predicate `ignore_case` option (optional Unicode lowercase wildcard matching; parity 250 checks) (ADR 0101).
- M96 landed: `percent` transform (percentage share of group sum per `group_by`; parity 252 checks) (ADR 0102).
- M97 landed: HTML accessible-table export (`to_html` / wasm `html`; parity 254 checks) (ADR 0103).
- M98 landed: `top_n` transform (per-partition top rows by field/order; parity 256 checks) (ADR 0104).
- M99 landed: `log` transform (natural logarithm of a positive numeric field; parity 258 checks) (ADR 0105).
- M100 landed: `exp` transform (natural exponential of a finite numeric field; parity 260 checks) (ADR 0106).
- M101 landed: wasm events dispatch after the context borrow is released (host callbacks may query `tooltip`/`legend_layout` synchronously) and fluxen's FoF Addon renders tooltip and clickable legend overlays (ADR 0107).
- M102 landed: continuous colour legend data (`ColorLegend` on `Controls`, wasm `color_legend`) and a fluxen gradient legend overlay (ADR 0108).
- M103 landed: `quantile` aggregate/window op with optional `q` and linear interpolation (parity 264 checks) (ADR 0109).

Examples live in [examples/](examples/) and the fixed-layout acc gallery in [examples/gallery/](examples/gallery/); the crate is `crates/fof`.
