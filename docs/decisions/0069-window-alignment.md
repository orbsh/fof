# 0069 — Window alignment (trailing, leading, centered)

Status: **Accepted** (2026-12-24).

## Context

`window` only looked backward (trailing). Centered moving averages are a standard
time-series summary, and leading windows are needed for look-ahead comparisons. M63 adds an
optional `align` to the window transform while keeping trailing as the default.

## Decision

- Spec (`spec.rs`): new `WindowAlign` enum (`Trailing`, `Centered`, `Leading`, snake_case JSON)
  exported from the crate root; `Transform::Window` gains
  `#[serde(default, skip_serializing_if = "Option::is_none")] align: Option<WindowAlign>`.
  Omitting `align` serializes no key and behaves as trailing.
- Evaluation (`data.rs`): for each row at `position` in its series group of length `n`:
  - trailing: `[position.saturating_sub(size - 1), position]`;
  - leading: `[position, (position + size - 1).min(n - 1)]`;
  - centered: `back = (size - 1) / 2`, `forward = size - 1 - back`, window
    `[position.saturating_sub(back), (position + forward).min(n - 1)]` (odd sizes symmetric;
    even sizes add the extra slot forward; windows shrink at series edges).
  All ops (`sum`, `mean`, `median`, `first`, `last`, `variance`, `std_dev`, `count`,
  `count_distinct`, `min`, `max`) use the selected window.
- Validation (`validate.rs`): `align` is a closed enum; invalid values fail deserialization.
  Numeric and output checks are unchanged.
- Native tests `tests/m63.rs` cover centered mean at edges, leading/trailing sums, default
  behavior/serialization and enum parsing (251 tests total).
- Wasm parity mounts centered-mean and leading/trailing window specs on `#host6`, checking
  values (186 checks total).

## Consequences

- Centered moving statistics and look-ahead windows are expressible without changing existing
  trailing specs.
- Workspace clippy, wasm32 clippy, wasm build and parity (186 checks) pass.
