# 0003 — Grammar vocabulary and transforms

Status: **Accepted** (2026-12-24).

## Context

GoG names marks by statistical type (`interval`, ...), and many charting libraries prime users
with preset chart names (`donut`, `arc`). Both hide what a figure actually is: a mark under a
coordinate. An LLM-facing grammar needs names whose meaning is immediate and whose axes stay
orthogonal.

## Decision

- **Marks** are the common-sense set: `bar`, `line`, `area`, `point`, with `rect`, `rule` and
  `text` later. A bar is a rect under a band scale; the mark vocabulary does not repeat scale or
  coordinate concepts.
- **Channels** are `x`, `y`, `color`, `size`, `shape`, and later channels added one by one.
- **Scale types** start with `linear`, `band` and `point`; `log` and `time` come later.
- **Coordinates**: `cartesian` first; `theta` and `polar` added in M6 (ADR 0012).
- **Transforms** are a closed small set: `filter`, `sort`, `aggregate`, plus the layout-class
  `stack`, `dodge` and `smooth`. `bin`, `fold`, `window` and friends come later. Each transform's
  semantics is written down and testable.
- **Facets and small multiples** are not in the grammar at first: several charts are composed in a
  layout (the way fluxen's radar example composes several charts).

## Consequences

- New capabilities are added to one axis (a mark, a channel, a scale type, a coordinate, a
  transform) rather than as a preset chart kind.
- Preset chart names do not enter the grammar.
- The transform set stays closed per revision; an extension is a grammar decision, not a plugin.
