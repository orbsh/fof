# 0002 — Four departures from Grammar of Graphics

Status: **Accepted** (2026-12-24).

## Context

Wilkinson's *Grammar of Graphics* treats a graphic as a composition of orthogonal parts: data
table, variables mapped to visual channels, scales, geometric marks, transforms/statistics, a
coordinate system and facets. Its advantage for machines is that the author states only the
semantic mapping (which field goes to which channel) while the engine derives domains, ticks and
screen geometry from the data. GoG is the inspiration and not law: several of its shipped
behaviours are traps for machine consumers.

## Decision

FoF keeps GoG's orthogonal-parts model and departs in four places:

1. **State is a value.** The renderer input is a complete state (spec, data, reader state), never
   a patch or merge tree. An update replaces the state; the engine diffs internally. A deleted key
   cannot persist.
2. **Series are explicit.** A series grouping/identity is declared (`series: {field: ...}`), never
   inferred from how many values a colour channel happens to carry. Legend items, colours,
   selection and event identity all hang on that first-class object.
3. **Presentation axes and interactivity are data in the spec.** Which coordinates, marks and
   stacking arrangements the reader may switch, whether marks are selectable or brushable — all
   declared in the spec. The engine ships no such defaults. The control surface is exported as data
   too (legend entries, current states, available actions), so a host can draw it in HTML with its
   own style tokens or inside the canvas.
4. **No hidden data-dependent defaults.** Anything the engine derives is either fixed by a rule in
   the contract or reported in the readout. No auto-legend, no auto-tooltip and no other "helpful"
   behaviour the spec did not ask for.

## Consequences

- The renderer entry point takes the full state every time; incremental updates are a host-side
  convenience over the same pure function.
- A figure cannot acquire a legend, colour assignment or tooltip the spec did not declare.
- Derived facts are visible to a reader in the scene/readout instead of living only in pixels.
