# 0028 — Time-string interpolation in transitions

Status: **Accepted** (2026-12-24).

## Context

ADR 0018/0020 refused common-row non-numeric field mismatches (`transition.fields`), which meant
a time axis keyed by ISO date strings could not animate its dates: only numeric fields
interpolated, and time strings had to be duplicated into a numeric display field. M22 lets
time-parseable strings interpolate in their own right.

## Decision

- In a common row, when a non-numeric field differs between the two frames and both values are
  `Value::Str` parseable by the existing time grammar (`parse_time_str`: `YYYY-MM-DD`,
  `YYYY-MM-DD[T ]HH:MM[:SS[.fff]][Z|±HH:MM|±HHMM]`, missing zone = UTC):
  - both are converted to UTC epoch milliseconds and interpolated linearly with progress;
  - the interpolated milliseconds are formatted as canonical UTC ISO-8601
    `YYYY-MM-DDTHH:MM:SS.mmmZ` (floored to milliseconds) via a crate-internal
    `format_time_ms`;
  - endpoints stay exact: `t <= 0` returns the source string verbatim, `t >= 1` returns the
    target string verbatim (including its original offset or date-only spelling);
  - timezone offsets are normalised to UTC, so `+08:00` strings interpolate in UTC;
  - an interpolated time outside the four-digit calendar range (year 0..=9999) is refused at
    `transition.fields`.
- Identical non-numeric values still pass through untouched. Mismatched booleans, nulls,
  arbitrary non-time strings, or one time string paired with a non-time value remain refused at
  `transition.fields`.
- Entering and exiting rows are unchanged: entering rows keep their target non-numeric values
  and exiting rows keep their source values for the whole transition.
- No new API or payload is added: the behaviour flows through `Transition::new`,
  `Transition::from_delta`, wasm `transition_start`/`transition_delta` and the JS timer wrapper
  automatically.

## Consequences

- Time-scaled charts can animate ISO date fields without synthetic numeric columns; intermediate
  frames remain valid time strings for scene building and time scales.
- Non-time strings (for example labels) and numeric strings are not interpolated and still
  require equal values or a host-side transform.
- `tests/m22.rs` covers linear UTC interpolation, endpoint exactness, offset normalisation,
  refusal of non-time/non-numeric mismatches and entering-row behaviour (118 native tests total);
  the wasm parity suite is unchanged (75 checks) because no wasm surface changed.
- Automatic baseline inference from geometry landed in M24 (ADR 0030); geometry path morphing
  landed as a primitive in M25 (ADR 0031); cross-mark scene morphing landed in M26 (ADR 0032);
  `MorphTransition` landed in M27 (ADR 0033); the fluxen wasm build step landed in M28
  (ADR 0034); the acc direct JSON bridge landed in M23 (ADR 0029).
