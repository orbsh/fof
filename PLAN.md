# FoF — Form of Figures

Status: **founding plan** (2026-12-24). The rulings in this document were settled in the design
conversation that started in fluxen; it is the project ledger until decisions split out into ADRs
under `docs/decisions/`. Project docs are English.

Decisions split out: `0001` positioning, `0002` departures from GoG, `0003` grammar vocabulary and
transforms, `0004` external interface, `0005` encoding and carriers, `0006` kernels and
implementation split, `0007` typed spec grammar, `0008` scales, scene graph and SVG, `0009` data
deltas, reader state and canonical build, `0010` hit testing, interaction events and reader
interaction state, `0011` wasm carrier, canvas 2D backend and fluxen Addon module, `0012` carriers,
non-cartesian coordinates, layout polish and small multiples, `0013` log scales, continuous
colour, shape channel and per-series mark overrides, `0014` cartesian grid, polar axes and theta
donut hole, `0015` rect/rule/text marks and the text channel, `0016` time scales, `0017`
sequential palette token and polar label collision handling, `0018` row-driven transitions,
`0019` cross-chart linkage local slot, `0020` transition entering/exiting rows, `0021` wasm
linkage binding, `0022` wasm transition binding, `0023` multi-field linkage tuples, `0024` JS
transition timer wrapper, `0025` persistent linkage slot text, `0026` transition field
baselines, `0027` transition from delta, `0028` time-string interpolation, `0029` acc direct
JSON bridge, `0030` inferred transition baselines, `0031` geometry path morphing, `0032`
cross-mark scene morphing, `0033` `MorphTransition` wrapper, `0034` fluxen wasm build step,
`0035` wasm morph transition binding, `0036` JS timeout/force-finish, `0037` brush drag preview,
`0038` tooltip declaration/layout, `0039` axis and legend hit testing, `0040` keyboard
navigation, `0041` scene snapshot JSON, `0042` accessible table readout, `0043` bin transform,
`0044` fold transform, `0045` window transform, `0046` legend click toggle, `0047` wasm SVG
export, `0048` focus highlight painting, `0049` cumsum transform, `0050` wasm schema export,
`0051` wasm PNG export, `0052` wasm validation export, `0053` normalize transform, `0054` diff
transform, `0055` accessible table interaction state, `0056` static legend painting, `0057`
limit transform, `0058` rank transform, `0059` scaled PNG export, `0060` median aggregate,
`0061` lag transform, `0062` first/last aggregate ops, `0063` variance/std_dev ops, `0064`
count_distinct op, `0065` wasm mark hit testing, `0066` continuous-scale pixel mapping, `0067` discrete-scale category mapping, `0068` rename
transform, `0069` window alignment, `0070` mode aggregate op, `0071` select transform, `0072` wasm state
export, `0073` drop transform, `0074` wrapped legend layout, `0075` clamp transform, `0076` dedupe transform, `0077` wrapped legend static exports, `0078` limit offset, `0079` fill transform, `0080` accessible CSV export, `0081` drop_null transform, `0082` reverse transform, `0083` range aggregate/window op, `0084` null filter predicates, `0085` sample transform, `0086` product aggregate/window op, `0087` running extrema, `0088` cumprod transform, `0089` window group_by, `0090` cumulative group_by, `0091` markdown export, `0092` diff/lag group_by, `0093` in predicate, `0094` like predicate, `0095` smooth group_by, `0096` between predicate, `0097` fluxen integration, `0098` round transform, `0099` ewma transform, `0100` zscore transform, `0101` like ignore_case, `0102` percent transform, `0103` html export, `0104` top_n transform, `0105` log transform, `0106` exp transform, `0107` reentrant-safe wasm events
and browser overlays, `0108` continuous colour legend, `0109` quantile op.

## 0. The name

FoF = **Form of Figures**, a homage to the **Grammar of Graphics** (GoG): the same X-o-X abbreviation
shape and the same "<X> of <X>" form. Grammar → Form: GoG is the grammar that assembles graphics;
FoF is the form a figure takes. Form (morph) is what the library computes — a scene — and figure is
what the reader sees. Because GoG is obscure outside visualization research, the docs carry a short
primer (§2).

## 1. Positioning

FoF is a standalone Rust data-visualization library: data plus a declarative spec in, a figure out;
LLM-first; a wide, orthogonal, complete external interface. It has its own repository and release
cadence — the surface is large and does not follow any host's cadence.

What it is:

- a closed grammar of figures (data, channels, scales, marks, coordinates, transforms, presentation
  axes, interaction) with JSON Schema, diagnostics and a draw readout;
- a Rust core that runs natively (server-side SVG/PNG, headless tests) and as wasm in the browser —
  one core, several carriers;
- host-agnostic: it knows nothing about any host's style tokens, slots or uplink vocabulary.

What it is not:

- not a preset chart-type library (no "chart type: bar"; marks + channels + coordinate compose a
  figure);
- not a 3D / force-graph / GIS renderer;
- not a change to the existing fluxen chart module: `assets/modules/g2chart` stays untouched and
  usable; FoF reaches fluxen later through a thin Addon module (§7).

Provenance: FoF grows out of fluxen's `g2chart` experience. The measured costs in fluxen ADR 0051
and ADR 0053 — the legend rebuilt in HTML because the library's legend is a canvas scene, an
options-patch API with no `update()`, series inferred from a colour channel's value count,
layer-scoped grouping transforms, a module keeping a second state model — are the failures this
library is designed against.

## 2. Grammar of Graphics: the inspiration, and where FoF departs

**Primer.** Wilkinson's *Grammar of Graphics* (1999) treats a statistical graphic not as a fixed
chart type but as a composition of orthogonal parts: a data table; variables mapped to visual
channels (x, y, colour, size, shape); scales mapping a data domain to a screen range; geometric
marks (bar, line, area, point…); transforms and statistics computed on the data; a coordinate system
(cartesian, theta, polar); facets. A pie chart is a bar mark under a theta coordinate; an unusual
figure is a new combination of the same parts, not a new chart kind. Its advantage for machines —
and for LLMs in particular — is that the author states only the semantic mapping (which field goes
to which channel) while the engine derives domains, ticks and screen geometry from the data; the
same idea underlies Vega-Lite and AntV G2, which is where models have seen it.

**Departures from GoG as shipped (ruled):**

1. **State is a value.** The renderer input is a complete state (spec, data, reader state), never a
   patch or merge tree. An update replaces the state; the engine diffs internally. This removes the
   options-patch failure where a deleted key persists.
2. **Series are explicit.** A series grouping/identity is declared (e.g. `series: {field: ...}`),
   not inferred from how many values a colour channel happens to carry. Legend items, colours,
   selection and event identity all hang on that first-class object.
3. **Presentation axes and interactivity are data in the spec.** Which coordinates, marks and
   stacking arrangements the reader may switch; whether marks are selectable or brushable. The
   engine ships no such defaults. The control surface is exported as data too (legend entries,
   current states, available actions), so a host can draw it in HTML with its own style tokens or
   inside the canvas.
4. **No hidden data-dependent defaults.** Anything the engine derives is either fixed by a rule in
   the contract or reported in the readout. No auto-legend, no auto-tooltip, no "helpful" behaviour
   the spec did not ask for — for a machine, a silent default is a trap.

**Vocabulary.** Mark names are the common-sense words — `bar`, `line`, `area`, `point` (plus
`rect`, `rule`, `text` later), not GoG's literal names (`interval`…): the axes stay orthogonal (a
bar is a rect under a band scale). Channel names are `x`, `y`, `color`, `size`, `shape`…; scale
types `linear`, `band`, `point` (log/time later); coordinates `cartesian`, `theta`, `polar`.

**Transforms.** A closed small set to start: `filter`, `sort`, `aggregate`, plus layout-class
`stack`, `dodge`, `smooth`. `bin`, `fold`, `window` and friends come later; each transform's
semantics is written down and testable. Facets and small multiples are not in the grammar at first:
compose several charts in a layout (the way fluxen's radar example already does it).

## 3. The external interface: wide, orthogonal, complete

A traditional library's external interface is roughly "spec in, pixels out", plus a callback. The
scales and ticks, each mark's screen geometry, hit testing, hover/selection state, the render target
and time are private — so the spec is tuned for a friendly API, not for addressability. With AI the
cost of glue collapses and what stays scarce is a model whose every axis can be read and written
from outside: the skiff shape — one model, many carriers, everything observable and injectable.
FoF exposes eight seams, each a pure data contract:

1. **Spec in** — closed typed grammar plus JSON Schema; validation errors carry paths.
2. **Data in** — rows by id; deltas (append / update / remove), never a full resend.
3. **State in/out** — reader state is first-class: selection set, hover, hidden series, per-series
   mark and colour overrides, coordinate choice, stack mode, brush range. Snapshot-able, settable,
   replayable.
4. **Events out** — carry data identity (row id, series, value, range) and pointer context, not a
   library-shaped callback blob.
5. **Scene / introspection out** — everything computed is queryable: scales and domains, ticks,
   every mark's position and geometry, data↔pixel mapping, hit-test queries, and a draw readout
   (rows dropped, labels clipped, why a canvas is empty). This is the DOM/CDP equivalent for
   charts: an LLM, a test or an editor can ask "what was drawn" without pixels.
6. **Paint out (backend-swappable)** — scene → paint list → canvas 2D, SVG or PNG; fonts and text
   measurement come in from the host so headless and server rendering work.
7. **Style/theme in** — tokens and fonts; no colour literals.
8. **Time in** — transitions driven by data and an injectable clock; tests can switch animation
   off (realised in M12, ADR 0018: `Transition::at(elapsed_ms)`, duration 0 = target frame).

**Orthogonality:** data, encoding (field → channel), scale, mark, coordinate, transform, layout
(stack/dodge), presentation axes and interaction each change independently; every combination
either works or is rejected with a reason, never silently ignored. **Completeness:** every input
that can change the picture is inside these eight seams; no state hides in closures. The core is
three pure functions, all callable from outside:

    scene  = f(spec, data, reader_state)
    pixels = g(scene, backend)
    events = h(scene, pointer, reader_state)

## 4. Interaction

The chart is not permanently a drawing: data-level interaction is required, not a later maybe.

- Minimal set to settle: mark select (single / multi), hover readout, range brush. Cross-chart
  linkage channel (server round-trip vs a local slot) is open.
- Selection is a set of row ids (row identity is the row's `data.id`); events carry row id, series
  and values. Presentation gestures (mark shape, colour, coordinate, stack, hiding) stay local and
  do not uplink; data-level gestures do.
- Selection state survives streaming appends by id; rows that disappear are pruned from it; the
  rule on whole-spec replacement (prune vs clear) is open.
- Selection is settable from outside (programmatic), through the state seam.

## 5. Encoding and carriers

The core works on typed Rust values; serialization lives outside the core.

- **JSON text** — the LLM-facing form, examples, golden tests, schema; behind FoF's own `json`
  feature. The core and the typed carriers stay serde_json-free; only the text carrier (and the
  wasm module boundary, where fluxen passes JS values, fluxen ADR 0081) needs a JSON parser.
- **acc binary** — the world's wire, snapshots, replay; an optional feature. acc's two layers match
  the library's two kinds of data: the closed spec uses the schema-driven typed layer
  (`#[derive(AccWire)]` beside the serde derive; shared skip rules give canonical bytes) and open
  row records use the self-describing value layer, readable by a generic decoder without FoF's
  schema. acc-side prerequisite (ruled): drop `serde_json` from acc entirely, not merely gate it.
  acc's binary core never used it, and the JSON text converters are already direct text↔bytes that
  only borrow serde_json for scalars. Replace every JSON-tree type in acc with the native
  `acc::Value` (real Int/Uint/Float/Bytes, ordered maps), add `Encode`/`Decode` for `acc::Value` on
  the generic layer (today only `TypedCell` exists; the generic layer is `serde_json::Value`-only),
  and keep the text converters as the serde_json interop path (`serde_json::to_string` →
  `encode_value_json`; `decode_value_json` → `serde_json::from_str`, the perf penalty on the
  caller's side). Consumers to update: `acc-wasm` and fluxen's devtools decoder switch to
  `decode_value_json`; fluxen's `AccWire` open-value fields migrate from `serde_json::Value` to
  `acc::Value` (serde JSON codec through an optional `serde` feature on acc, or a local newtype
  bridging by text).
- JSON↔acc conversion is not our code: acc already ships generic-layer converters and
  schema-guided zero-tree conversions. Our cost is a feature flag plus a derive. JSON stays: it is
  the text form of the same typed spec, the only form an LLM writes, and the shape fluxen's Addon
  boundary already passes (JS values, fluxen ADR 0081).
- The LLM-facing schema is generated from the same type declaration (the schemars pattern fluxen
  uses for Accrete).

## 6. Kernels and implementation

- **Ours (the model):** scale and tick algorithms, layouts (stack/dodge, polar), mark geometry, hit
  testing, the state machine, the scene graph, the schema.
- **Borrowed kernels** (verify wasm compatibility and output quality before pinning): `kurbo`
  (paths/curves), `peniko` (colour), `tiny-skia` or `vello_cpu` (CPU raster), `ab_glyph` (glyph
  raster; complex text shaping may pull `cosmic-text`), `image`/`png` (PNG out). `plotters` 0.3.7
  is reference/fallback only. These are present in the local cargo registry today.
- **Backends:** canvas 2D in the host (browser), an SVG text writer, a PNG raster (native, SSR,
  headless tests).
- **Tests:** native headless layout/scene snapshots, hit-test tests, PNG goldens; the core needs
  no browser.

## 7. Fluxen integration (landed, M91)

- `assets/modules/g2chart` in fluxen is untouched and stays usable.
- Integration shape (landed in M91, ADR 0097): fluxen's `assets/modules/fof/index.js` Addon
  adaptor is a thin shell over the FoF wasm carrier. It resolves page tokens (`--fg`, `--bg`,
  `--muted-fg`, `--primary`, `--error`, `--warn`, `--border-color`) into the complete FoF `Style`,
  reads the initial `{ spec, data?, state? }` payload from the Addon `data` slot, forwards each row
  of the Addon `updates` list slot (a FoF delta) to `apply`, and lets `host.send(event, payload)`
  reach the Addon `sink` (example `sink: {dest: fof/select}`). The library itself knows nothing
  about fluxen's tokens, slots or uplink.
- Example `examples/yaml/34.fof.addon.yaml` mounts from `fof_chart`, appends a `row_delta` through
  `fof_updates`, and declares hover/select/brush interaction; `Dockerfile` pins FoF commit
  `516a1e80aa2e8515918b2748231ca1f5c8436532` (M90) with its tarball sha256, and the deployed
  `crates/ui_leptos/assets/fof/` copy carries the matching wasm/glue/adaptor.
- The same core runs natively and as wasm — one core, several carriers.

## 8. Milestones (draft)

- **M0** — founding design (this document); split into ADRs under `docs/decisions/` as decisions
  firm: spec grammar, external interface, state model, interaction vocabulary.
- **M1** — typed spec (bar/line/area/point; cartesian first) + schema + validation diagnostics with
  paths. Done (2026-12-24): `crates/fof` with inline data (`data.rows`), the four mark types,
  channel/scale declarations, the closed transform set and paths/codes on every diagnostic;
  JSON Schema behind `schema`; examples in `examples/`; decision in ADR 0007.
- **M2** — scales (linear/band/point) + ticks + axes and labels; scene graph; SVG backend + PNG;
  native tests. Done (2026-12-24): transform evaluation (filter/sort/aggregate), linear ticks,
  band/point scales, mark geometry (bar, line, area, point), axes and labels, scene readouts
  (scales, axes, marks, readout counters), SVG backend and PNG backend (`tiny-skia` + `ab_glyph`,
  feature `png`); ADR 0008. Still open: layout transforms (dodge/smooth; landed in M6), shape
  channel and continuous colour scales (landed in M7).
- **M3** — data rows by id and deltas; reader state (coordinate, mark, stack, hidden, overrides);
  canonical build from (spec, data, state). Done (2026-12-24): atomic `DataDelta`
  (append/update/remove by id), `Presentation` declarations on the spec, `ReaderState` with
  coordinate/mark/stack/hidden_series/overrides, `build_scene_with(spec, data, state, view, style)`
  and exported `Scene.controls` (available switches, current choices, legend); bar stacking on x
  or y. Still open: per-series mark overrides (landed in M7), stacking for line/area, layout
  transforms (dodge/smooth) — ADR 0009.
- **M4** — interaction: hit testing, selection/hover/brush; events with row identity; state in/out.
  Done (2026-12-24): `Spec.interaction` declarations (select single/multi, hover, linear brush
  axis), `ReaderState` selection/hover/brush with `retain_rows` pruning rule, scene hit testing
  (`hit_test`/`hit_test_all` with explicit tolerance), data↔pixel linear mapping, `events(scene,
  pointer, state)` for hover/leave/click/brush returning next state and `EventRow`-carrying
  events, mark selected/hovered flags with optional style highlight tokens, exported controls —
  ADR 0010. Still open: cross-chart linkage channel, in-progress drag state (landed M31,
  ADR 0037), tooltip content layout (landed M32, ADR 0038), axis/legend hit testing (landed M33,
  ADR 0039).
- **M5** — wasm + canvas 2D backend; fluxen Addon module; parity check on the existing examples.
  Done (2026-12-24): `crates/fof-wasm` (Addon contract mount/apply/update/resize/unmount,
  canvas 2D backend with DPR scaling and pointer wiring, JS-value JSON boundary),
  `assets/modules/fof` fluxen adaptor translating page tokens to style (example
  `34.fof.addon.yaml`), headless Chromium pixel/delta/pointer parity checks over the bar,
  line-series and aggregate examples — ADR 0011. Still open: fluxen container build step for the
  wasm artifacts (needs FoF published), bundle size trimming.
- **M6** — acc carrier; theta/polar coordinates; smooth/dodge/stack polish; small-multiples
  composition. Done (2026-12-24): `acc-carrier` (AccWire frames, open rows via acc value layer),
  `json` text carrier, `theta`/`polar` coordinates (wedge geometry, hit testing, `Scene.coordinate`),
  smooth per-series moving average, dodge, stacked area and negative bar stacks, and
  `small_multiples` composition with SVG/PNG paint-list reuse — ADR 0012. Still open: polar
  grid/axis chrome and theta label placement/donut inner radius, acc's direct JSON text converter
  bridge (descriptor → `typed::Spec`), per-series mark overrides (landed in M7), cross-chart
  linkage, animation.
- **M7** — mapping depth: log scales, continuous colour, shape channel, per-series mark overrides.
  Done (2026-12-24): `ScaleType::Log` (x/y/continuous colour, positive validation, power-of-ten
  ticks, linear-only geometry rules kept), continuous linear/log colour gradients over
  `Style.series_colors`, point `shape` channel (four-shape first-appearance mapping exported as
  `Scene.shapes`, more than four refused), mixed per-series mark overrides with per-mark scale
  checks (stacking/non-cartesian combinations refused) — ADR 0013. Still open: time scales, the
  `rect`/`rule`/`text` mark vocabulary, explicit sequential colour palette token.
- **M8** — axes and grid chrome: cartesian grid, polar axes/grid/labels, theta donut hole.
  Done (2026-12-24): `Style.grid_color`/`grid_width` grid lines on cartesian ticks,
  `Style.donut_hole` theta ring compression, polar outer ring + angular/radial ticks and labels
  (with styled spokes/rings), exported `Scene.polar_axes` readout — ADR 0014. Still open: time
  scales, `rect`/`rule`/`text` marks, explicit sequential palette token, polar label collision
  handling, acc direct text bridge, cross-chart linkage, animation.
- **M9** — mark vocabulary completion: `rect`, `rule`, `text` and the `text` channel.
  Done (2026-12-24): band-cell `rect` heatmap mark, full-plot threshold `rule` mark (horizontal
  or vertical from the value axis), `text` mark with `Encoding.text` band channel and
  `Geometry::Text`, shared dispatch/overrides/dodge rules — ADR 0015. Still open: time scales,
  explicit sequential palette token, polar label collision handling, acc direct text bridge,
  cross-chart linkage, animation.
- **M10** — time scales: ISO-8601/epoch-millisecond UTC time axis with calendar ticks.
  Done (2026-12-24): `ScaleType::Time` on x/y (point/line/rule support, linear geometry rules
  kept), `parse_time_str`/`time_ms` utilities, deterministic UTC tick rules (hour/day/month/year),
  `scale_requires_time` validation, continuous ms readout — ADR 0016. Still open: explicit
  sequential palette token, polar label collision handling, acc direct text bridge, cross-chart
  linkage, animation.
- **M11** — sequential palette token and polar label collision handling.
  Done (2026-12-24): `Style.sequential_colors` (continuous stops, ≥2 colours, fallback to
  `series_colors`), deterministic polar label placement (angle-dependent anchors, outward/ray
  pushes against placed boxes, `PolarTick.label_at`/`label_anchor`) — ADR 0017. Still open: acc
  direct text bridge, cross-chart linkage, animation.
- **M12** — row-driven transitions (the "time in" seam): `Transition`, `TransitionTiming`,
  `Easing`, `Transition::at(elapsed_ms)` over interpolated numeric rows with a caller-supplied
  clock (duration 0 returns the target frame) — ADR 0018. Still open: acc direct text bridge,
  cross-chart linkage, row insertion/removal transitions.
- **M13** — cross-chart linkage channel, settled as a local value slot: `LinkSlot` (field plus
  distinct values), `link_slot_from_selection`, `linked_rows` and `state_with_link` (pure
  selection projection and clear, no events/feedback); host owns the slot in memory — ADR 0019.
  Still open: acc direct text bridge, row insertion/removal transitions, wasm JS linkage binding.
- **M14** — transition entering/exiting rows: row ids may differ between frames; entering rows
  grow numeric fields from zero (non-numeric target values kept), exiting rows shrink to zero and
  disappear at the target; output order target rows then exiting rows; endpoints deterministic —
  ADR 0020. Still open: acc direct text bridge, wasm JS linkage binding, per-field baselines,
  path morphing, non-numeric interpolation.
- **M15** — wasm linkage binding: `fof-wasm` exports `link_slot(id, field)`, `link_rows(id, slot)`
  and `apply_link(id, slot)` over the local slot (`{ field, values }` or `null`); strict scalar
  parsing, atomic rebuild, no events, parity page extended with a third host — ADR 0021. Still
  open: acc direct text bridge, fluxen wasm build step, multi-field/remote linkage, JS bindings
  for transitions.
- **M16** — wasm transition binding: `transition_start(id, payload)`, `transition_at(id, elapsed_ms)
  -> bool`, `transition_cancel(id)`; source is the committed document, host owns the clock,
  completion commits the target document and clears the active transition, other mutations cancel
  it, no events; parity page fourth host — ADR 0022. Still open: acc direct text bridge, fluxen
  wasm build step, multi-field/remote linkage, JS timer wrapper.
- **M17** — multi-field linkage slots as key tuples: `LinkSlot { fields, tuples }` with
  `LinkSlot::single` convenience, tuple-exact matching (no Cartesian products), field/tuple
  validation (`link.fields`, `link.tuples`, `link.field`), wasm `link_slot(id, fields)` accepting
  a string or array and canonical `{ fields, tuples }` JS shape — ADR 0023. Still open: acc direct
  text bridge, fluxen wasm build step, remote/persistent slots, JS timer wrapper.
- **M18** — JS transition timer wrapper: `crates/fof-wasm/js/transition.js` exports
  `playTransition(wasm, ctx, payload, scheduler?)` owning the RAF loop, first-frame timestamp,
  cancellation (`false`) and completion (`true`) promise, optional scheduler injection for tests;
  parity page fake-scheduler checks — ADR 0024. Still open: acc direct text bridge, fluxen wasm
  build step, remote/persistent slots.
- **M19** — persistent linkage slot text: `link_slot_to_json`/`link_slot_from_json` (`json`
  feature, strict `{ fields, tuples }`, scalar values, shape validation, non-finite refusal),
  `LinkSlot::validate`, wasm `link_slot_text`/`link_parse` and string-token acceptance in
  `link_rows`/`apply_link`; parity page token checks — ADR 0025. Still open: acc direct text
  bridge, fluxen wasm build step.
- **M20** — per-field transition enter/exit baselines: `TransitionBaselines { enter, exit }`,
  `Transition::with_baselines`, finite/numeric validation at `transition.baselines`, wasm
  `transition_start` optional `baselines` payload; parity page baseline checks — ADR 0026. Still
  open: acc direct text bridge, fluxen wasm build step, non-numeric interpolation, path morphing,
  `DataDelta` wrapper.
- **M21** — `DataDelta` convenience wrapper for transitions: `Transition::from_delta` (atomic
  apply on a clone, invalid delta -> `SceneError::Invalid`), wasm `transition_delta(id,
  { delta, duration_ms, easing?, baselines? })`, JS `playTransition` selects it for delta
  payloads; parity delta checks — ADR 0027. Still open: non-numeric interpolation, geometry path
  morphing, acc direct text bridge, fluxen wasm build step.
- **M22** — time-string interpolation in transitions: common-row ISO time strings interpolate
  in UTC milliseconds and emit canonical `...T..:..:..Z` mid-frames, endpoints exact, offsets
  normalised, other non-numeric mismatches still refused — ADR 0028. Still open: automatic
  baseline inference, geometry path morphing, acc direct text bridge, fluxen wasm build step.
- **M23** — acc direct JSON text bridge: `acc_json_spec_from_descriptor`, `acc_json_spec`,
  `acc_json_state_spec` under `acc-carrier`; struct/scalar/list/map/optional mapping, enums
  and tuples as `Variant`, depth/field-count fallbacks; `tests/m23.rs` round trips through
  acc's direct JSON converters — ADR 0029. Still open: automatic baseline inference, geometry
  path morphing, fluxen wasm build step.
- **M24** — automatic transition baselines from scene geometry: `TransitionBaselines::from_scene`
  uses the minimum of continuous `x`/`y`/`size` domains for numeric fields (skips discrete
  scales and time strings); point/bar/scatter tests — ADR 0030. Still open: geometry path
  morphing, fluxen wasm build step.
- **M25** — geometry path morphing: `Geometry::morph` interpolates same-variant parameters and
  point lists, resamples differing point counts by arc length, and converts cross-variant
  rect/circle/wedge/polyline/polygon/text shapes to closed polygons for morphing — ADR 0031.
  Still open: wiring morphing into cross-mark `Transition` scenes, fluxen wasm build step.
- **M26** — cross-mark scene morphing: `Element::morph` and `Scene::morph` pair marks/elements,
  morph geometry and paint, adopt target metadata, refuse mismatched dimensions/counts with
  `morph`/`morph.marks`/`morph.elements` — ADR 0032. Still open: `Transition`-level wrapper for
  different non-data specs, fluxen wasm build step.
- **M27** — `MorphTransition`: cross-spec scene transition wrapper around `Scene::morph` with
  shared timing/easing/zero-duration/clamping helpers; validates endpoint morphability at
  construction; exact endpoint frames — ADR 0033. Still open: fluxen wasm build step.
- **M28** — fluxen container wasm build step: Dockerfile builds `fof-wasm` from FoF commit
  `e945c69` (sha256-checked tarball, CLI 0.2.130 beside the shared 0.2.131), copies
  `index.js`/`fof_wasm.js`/`fof_wasm_bg.wasm` into the served assets, `.dockerignore` excludes
  local deployed copies — ADR 0034. All planned milestones M1–M28 landed.
- **M29** — wasm/JS binding for `MorphTransition`: `morph_transition_start` export,
  `ActiveTransition` driving both kinds through `transition_at`/`transition_cancel`,
  `playTransition` selects morph by `morph === true` and strips the marker; parity `#host5`
  (15 checks, 90 total) — ADR 0035.
- **M30** — JS timer wrapper timeout/force-finish: `playTransition` optional `options.timeout_ms`
  (scheduler timeout pair or global fallback) and controller `finish()`, applying to row, delta
  and morph payloads; parity `#host5` checks (102 total) — ADR 0036.
- **M31** — in-progress brush drag preview: `PointerEvent::BrushPreview`/`Event::BrushPreview`
  update brush and selection live and emit `brush_preview`; wasm pointermove previews after the
  4 px drag threshold, pointerup commits `brush` — ADR 0037.
- **M32** — tooltip declaration and layout: `interaction.tooltip { fields, title? }` with
  validation, deterministic `tooltip_layout` metrics/placement, wasm `tooltip(ctx, row_id, x, y)`
  export and parity checks — ADR 0038.
- **M33** — axis and legend hit testing: `Scene::hit_test_axis[_all]` for baseline/tick/label
  boxes, `Scene::legend_layout` (horizontal/vertical fixed metrics) and `Scene::hit_test_legend`,
  plus wasm `axis_hit`/`legend_layout`/`legend_hit` exports and parity checks — ADR 0039.
- **M34** — keyboard navigation and accessible row focus: `ReaderState.focus`/`Controls.focus`,
  `Key`/`key_event` focus movement and selection activation, `focus`/`activate` events, wasm
  `key(ctx, key, extend)` export and parity checks — ADR 0040.
- **M35** — scene snapshot JSON export: `Serialize` for scene/introspection types and plain
  scalar `Datum`, `scene_to_json` behind `json`, wasm `scene_json(ctx)` export and parity
  checks — ADR 0041.
- **M36** — accessible data table readout: `AccessibleTable`/`Scene::accessible_table` deriving
  columns, visible rows, row ids and a deterministic structural summary; wasm
  `accessible_table(ctx)` export and parity checks — ADR 0042.
- **M37** — `bin` data transform: quantise a numeric field to lower bin edges into `as`, with
  validation codes and parity histogram checks — ADR 0043.
- **M38** — `fold` data transform: wide-to-long rows with key/value fields, profile propagation,
  validation codes and parity checks — ADR 0044.
- **M39** — `window` data transform: per-series rolling sum/mean/min/max/count into `as`, with
  validation codes and parity checks — ADR 0045.
- **M40** — legend click toggle: `toggle_legend` state/event rule, wasm `legend_click` with
  `legend_toggle` event and parity checks — ADR 0046.
- **M41** — wasm SVG export: `svg(ctx)` over core `to_svg` with state-sensitive output, escaping
  checks and parity checks — ADR 0047.
- **M42** — focus highlight painting: optional `Style.focus_color`, `MarkGeometry.focused`,
  selection > hover > focus precedence and parity checks — ADR 0048.
- **M43** — cumsum data transform: per-series running sum into `as`, validation codes and parity
  checks — ADR 0049.
- **M44** — wasm schema export: `spec_schema()` and `state_schema()` JSON strings over core
  schemars, with parity checks — ADR 0050.
- **M45** — wasm PNG export: `png(ctx, fontData)` returning PNG bytes over core `to_png`, with
  error and parity checks — ADR 0051.
- **M46** — wasm validation export: `validate(spec)` returning `{ ok, diagnostics }` over core
  `validate`, with parity checks — ADR 0052.
- **M47** — normalize data transform: group-sum shares into `as`, validation codes and parity
  checks — ADR 0053.
- **M48** — diff data transform: per-series differences from the previous row into `as`,
  validation codes and parity checks — ADR 0054.
- **M49** — accessible table interaction state: selected/hovered/focused row ids and hidden
  series on `AccessibleTable`, with parity checks — ADR 0055.
- **M50** — static legend painting: core `legend_elements` plus `to_svg_with_legend` /
  `to_png_with_legend` and wasm `svg_legend` / `png_legend`, with parity checks — ADR 0056.
- **M51** — limit data transform: keep the first `count` rows in current order, validation and
  parity checks — ADR 0057.
- **M52** — rank data transform: per-group ordinal rank into `as`, validation codes and parity
  checks — ADR 0058.
- **M53** — scaled PNG export: `Element::scaled`, `to_png_scaled` /
  `to_png_with_legend_scaled`, wasm `png_scaled` / `png_legend_scaled`, with parity checks —
  ADR 0059.
- **M54** — median aggregate/window op: `AggregateKind::Median` with odd/even semantics and
  parity checks — ADR 0060.
- **M55** — lag data transform: per-series value from an earlier row into `as`, validation codes
  and parity checks — ADR 0061.
- **M56** — first/last aggregate and window ops: `AggregateKind::First`/`Last` with aggregate
  and window semantics plus parity checks — ADR 0062.
- **M57** — variance/std_dev aggregate and window ops: population denominator, numeric
  validation and parity checks — ADR 0063.
- **M58** — count_distinct aggregate and window op: distinct scalar labels per group/window,
  the only op allowing non-numeric window input — ADR 0064.
- **M59** — wasm mark hit testing exports: `mark_hit`/`mark_hits` over core hit tests with
  parity checks — ADR 0065.
- **M60** — continuous-scale pixel/value mapping: log/time support in core mapping methods and
  wasm `pixel_at_value`/`value_at_pixel` exports with parity checks — ADR 0066.
- **M61** — discrete-scale category mapping: band/point `pixel_at_label`/`label_at_pixel` core
  methods and wasm exports with parity checks — ADR 0067.
- **M62** — rename data transform: `Transform::Rename { from, to }` with schema propagation and
  validation codes — ADR 0068.
- **M63** — window alignment: optional `align` (`trailing` default, `leading`, `centered`) on
  `Transform::Window` with parity checks — ADR 0069.
- **M64** — mode aggregate and window op: most frequent datum/value with earliest-first tie
  resolution and parity checks — ADR 0070.
- **M65** — select data transform: keep only listed fields, schema projection and validation
  codes — ADR 0071.
- **M66** — wasm effective state export: `state_json(ctx)` returns the current `ReaderState`
  JSON for persistence/inspection with parity checks — ADR 0072.
- **M67** — drop data transform: remove listed fields, schema pruning and validation codes —
  ADR 0073.
- **M68** — wrapped horizontal legend layout: core layout/elements/hit/toggle plus wasm
  exports for `max_width` wrapping with parity checks — ADR 0074.
- **M69** — clamp data transform: optional min/max bounds on a numeric field with validation
  codes and parity checks — ADR 0075.
- **M70** — dedupe data transform: keep the first row per key tuple with validation codes and
  parity checks — ADR 0076.
- **M71** — static SVG/PNG exports with wrapped legend layout: core `to_*_with_legend_wrapped`
  helpers plus wasm `svg/png_legend_wrapped` exports — ADR 0077.
- **M72** — limit transform offset: optional `offset` skips rows before taking `count` with
  parity checks — ADR 0078.
- **M73** — fill data transform: replace null/missing numeric values with a finite constant,
  separate output field and validation codes — ADR 0079.
- **M74** — accessible table CSV export: `AccessibleTable::to_csv`/`Scene::to_csv` plus wasm
  `csv(ctx)` with parsing checks — ADR 0080.
- **M75** — drop_null data transform: drop rows with null/missing listed fields, schema
  completion updating and validation codes — ADR 0081.
- **M76** — reverse data transform: reverse current row order with parity checks — ADR 0082.
- **M77** — range aggregate and window op: max minus min in both places with numeric validation
  — ADR 0083.
- **M78** — null filter predicates: `is_null`/`not_null` with boolean composition and parity
  checks — ADR 0084.
- **M79** — sample data transform: deterministic stride downsampling with validation and parity
  checks — ADR 0085.
- **M80** — product aggregate and window op: multiplicative reduction with numeric validation
  — ADR 0086.
- **M81** — running extrema transforms: `cummax`/`cummin` per-series running extrema — ADR 0087.
- **M82** — running product transform: `cumprod` per-series running product — ADR 0088.
- **M83** — window explicit group_by partitions: optional group_by combined with series with
  validation — ADR 0089.
- **M84** — cumulative transforms explicit group_by partitions: shared partition and validation
  helpers across cumsum/cumprod/cummax/cummin — ADR 0090.
- **M85** — accessible table Markdown export: `to_markdown` plus wasm `markdown(ctx)` — ADR 0091.
- **M86** — diff and lag explicit group_by partitions: shared partition/validation helpers with
  duplicate diagnostic — ADR 0092.
- **M87** — `in` filter predicate: scalar membership list with validation and parity checks —
  ADR 0093.
- **M88** — `like` filter predicate: anchored `*`/`?` wildcard string matching — ADR 0094.
- **M89** — smooth explicit group_by partitions: moving average per series/group slice —
  ADR 0095.
- **M90** — `between` numeric range filter predicate: inclusive low/high bounds with numeric
  validation — ADR 0096.
- **M91** — fluxen integration: complete Addon module theme/data/update/event mapping and
  streaming example; Dockerfile pinned to FoF M90 — ADR 0097.
- **M92** — round numeric transform: fixed decimal digits with validation codes and parity
  checks — ADR 0098.
- **M93** — ewma transform: exponential moving average with alpha and explicit group_by
  partitions — ADR 0099.
- **M94** — zscore transform: per-group standardization with shared group_by duplicate validation
  across normalize/rank/zscore — ADR 0100.
- **M95** — `like` predicate `ignore_case` option: optional Unicode lowercase matching —
  ADR 0101.
- **M96** — `percent` transform: percentage share of group sum with explicit group_by and
  validation codes — ADR 0102.
- **M97** — HTML accessible-table export (`to_html` / wasm `html`) — ADR 0103.
- **M98** — `top_n` transform: per-partition row selection by field/order with original-order
  output — ADR 0104.
- **M99** — `log` transform: natural logarithm of a positive numeric field with validation codes
  — ADR 0105.
- **M100** — `exp` transform: natural exponential of a finite numeric field — ADR 0106.
- **M101** — reentrant-safe wasm event dispatch plus external browser overlays: tooltip and
  clickable legend in the fluxen Addon module — ADR 0107.
- **M102** — continuous colour legend data on `Controls` (`ColorLegend`), wasm `color_legend`
  export and fluxen gradient legend overlay — ADR 0108.
- **M103** — `quantile` aggregate/window op with optional `q` and validation codes — ADR 0109.

## 9. Open questions

- Minimal interaction set: settled (2026-12-24, ADR 0010) — "select (single/multi) + hover readout
  + range brush" is the v1 surface; range brush enters the engine now (linear position axis in
  data units).
- Cross-chart linkage channel: settled (2026-12-24, ADR 0019) — local value slot (`LinkSlot`
  field + distinct values), pure host-side projection `link_slot_from_selection` /
  `linked_rows` / `state_with_link`; no server round-trip in the core.
- Text shaping: `ab_glyph` first; `cosmic-text` if complex shaping is needed.
- Raster kernel: settled (2026-12-24) — `tiny-skia`, verified for wasm compatibility and pinned.
- Time/animation scope for v1: settled (2026-12-24, ADR 0018/0020) — transitions are row-driven
  with a caller clock, including entering/exiting rows; non-numeric interpolation remains open
  (per-field enter/exit baselines landed in M20, geometry path morphing in M25).
- Spec/data split: settled for M1 — inline `data.rows` in the spec; a separate delta seam comes
  with M3 (ADR 0007).
