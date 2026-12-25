# 0016 — Time scales

Status: **Accepted** (2026-12-24).

## Context

ADR 0003 promised `time` after the initial scale set. M10 adds it to the scale vocabulary, the
validator, the scene builder and the readout without changing the data carrier: time values stay
ordinary scalar row fields.

## Decision

### Values

- A `time` scale accepts either ISO-8601 strings or numeric Unix epoch milliseconds (UTC).
  ISO-8601 accepted forms: `YYYY-MM-DD` (midnight UTC) or
  `YYYY-MM-DD[T ]HH:MM[:SS[.fff]][Z|±HH:MM|±HHMM]`; a missing timezone means UTC; offsets are
  applied to produce UTC. Fractional digits beyond milliseconds are truncated.
- Internally every time value becomes `f64` milliseconds since `1970-01-01T00:00:00Z`.
- Validation checks every row value with `scale_requires_time` at the channel's `field` path
  (non-positive/non-finite numbers, malformed strings, booleans and non-scalars are refused).
  Numeric finite values are accepted as epoch milliseconds.

### Scale and channels

- `ScaleType::Time` is available on `x` and `y` positions. `point` accepts it on either axis;
  `line` accepts it on `y`; `rule` accepts it as its continuous value axis; bars, areas, stacking,
  dodging, brushes and theta/polar keep their existing linear/band rules and refuse time where
  they require linear scales. `color`, `size`, `shape` and `text` channel rules are unchanged.
- The built scale maps the UTC millisecond domain linearly onto the position range. A zero-width
  domain expands by ±1 day. `Scene.scales` reports `ScaleType::Time` with a `Continuous` domain
  in epoch milliseconds and tick values in milliseconds. Data↔pixel helpers in `interact` stay
  linear-only (`None` for time channels), like log colour.

### Ticks and labels (UTC, deterministic rules)

- Span ≤ 2 days: steps from 15 min, 30 min, 1 h, 2 h, 3 h, 6 h, 12 h — the first step whose
  count is ≤ 8 (aligned to epoch multiples); labels `YYYY-MM-DD HH:MM`.
- Span ≤ 90 days: steps from 1, 2, 7, 14, 28 days (first with count ≤ 8, epoch-aligned day
  multiples); labels `YYYY-MM-DD`.
- Span ≤ 3 years: calendar month ticks, step 1/3/6 months by span, aligned to month starts;
  labels `YYYY-MM`.
- Longer spans: calendar year ticks, step 1/2/5/10/20/50/100 years, aligned to multiples of the
  step; labels `YYYY`.
- If a range yields no ticks, the domain endpoints are emitted with day labels.

## Consequences

- Time axes render through the existing SVG/PNG/canvas paint list and cartesian grid; no carrier
  or backend change is needed.
- Time zones other than explicit offsets, time-tick label localisation, time brushes and
  non-UTC calendar rules (weeks/months with local zones) remain open.
- Numeric epoch values remain plain numbers in transforms (`filter` comparison does not parse
  ISO strings as dates); transforms see the raw scalar representation.
