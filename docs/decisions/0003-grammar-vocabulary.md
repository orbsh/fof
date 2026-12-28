# 0003 — Grammar vocabulary and transforms

Status: **Accepted** (2026-12-24).

## Context

GoG names marks by statistical type (`interval`, ...), and many charting libraries prime users
with preset chart names (`donut`, `arc`). Both hide what a figure actually is: a mark under a
coordinate. An LLM-facing grammar needs names whose meaning is immediate and whose axes stay
orthogonal.

## Decision

- **Marks** are the common-sense set: `bar`, `line`, `area`, `point`, `text` (2D grammar; `area`
  was later folded into `line.fill`, and `rect`/`rule` were removed from 2D marks by ADR 0111 —
  heatmap waits for a 3D data mark and reference lines are annotations). A bar is a rect under a
  band scale; the mark vocabulary does not repeat scale or coordinate concepts.
- **Channels** are `x`, `y`, `color`, `size`, `shape`, `text`.
- **Scale types**: `linear`, `log`, `time`, `band` and `point`.
- **Coordinates**: `cartesian` first; `theta` and `polar` added in M6 (ADR 0012).
- **Transforms** are a closed small set: `filter`, `sort`, `aggregate`, `bin` (M37, ADR 0043),
  `fold` (M38, ADR 0044), `window` (M39, ADR 0045), `cumsum` (M43, ADR 0049), `normalize`
  (M47, ADR 0053), `diff` (M48, ADR 0054), `limit` (M51, ADR 0057), `top_n` (M98, ADR 0104), `rank` (M52, ADR 0058),
  `lag` (M55, ADR 0061), `rename` (M62, ADR 0068), `select` (M65, ADR 0071), `drop` (M67, ADR 0073), `clamp` (M69, ADR 0075), `round` (M92, ADR 0098), `ewma` (M93, ADR 0099), `zscore` (M94, ADR 0100), `percent` (M96, ADR 0102), `log` (M99, ADR 0105), `exp` (M100, ADR 0106), `dedupe` (M70, ADR 0076), `fill` (M73, ADR 0079), `drop_null` (M75, ADR 0081), `reverse` (M76, ADR 0082), `sample` (M79, ADR 0085), `cummax`/`cummin` (M81, ADR 0087), `cumprod` (M82, ADR 0088), plus the
  layout-class `stack`, `dodge` and `smooth`. Further
  transforms would be a later grammar decision. Each transform's semantics is written down and
  testable. Aggregate/window ops include `range` (M77, ADR 0083), `product` (M80, ADR 0086) and `quantile` with optional `q` (M103, ADR 0109). Filter predicates include
  `is_null`/`not_null` (M78, ADR 0084) `in` (M87, ADR 0093) `like` (M88, ADR 0094; `ignore_case` M95, ADR 0101) and `between` (M90, ADR 0096). `window` accepts optional `group_by` partitions
  (M83, ADR 0089); cumulative transforms do too (M84, ADR 0090); `diff`/`lag` accept
  optional `group_by` as well (M86, ADR 0092) and `smooth` does too (M89, ADR 0095).
- **Facets and small multiples** are not in the grammar at first: several charts are composed in a
  layout (the way fluxen's radar example composes several charts).

## Consequences

- New capabilities are added to one axis (a mark, a channel, a scale type, a coordinate, a
  transform) rather than as a preset chart kind.
- Preset chart names do not enter the grammar.
- The transform set stays closed per revision; an extension is a grammar decision, not a plugin.
