# 0007 — The typed spec grammar (M1)

Status: **Accepted** (2026-12-24, implemented in `crates/fof`). Verified: `cargo test
--features schema` 17 passed, clippy clean.

## Context

M1 needs a concrete typed spec: the grammar from ADR 0003 has to become Rust types with a JSON
shape, JSON Schema and validation diagnostics that carry paths. Two questions were settled first:
data is inline in the spec for the first revision (a separate data-table seam does not exist
yet — a spec plus its data is one value, which is what examples and golden tests need), and the
types for all four marks (`bar`, `line`, `area`, `point`) are defined at once even though
rendering comes later.

## Decision

**Spec shape.** A spec is a closed object — unknown keys are refused, not ignored:

```json
{
  "coordinate": "cartesian",
  "data": {"rows": [{"id": "r1", "fields": {"month": "Jan", "sales": 12}}]},
  "transforms": [],
  "series": {"field": "region"},
  "mark": "bar",
  "encoding": {
    "x": {"field": "month", "scale": "band"},
    "y": {"field": "sales", "scale": "linear"},
    "color": {"field": "region", "scale": "band"}
  }
}
```

- `coordinate`, `data`, `mark`, `encoding` are required; `transforms` is optional (absent means
  none) and `series` is optional.
- `coordinate` is `cartesian` in this revision; `theta` and `polar` are later additions.
- `mark` is one of `bar`, `line`, `area`, `point` (snake_case strings).
- `data.rows` is a list of `{id, fields}`: `id` is a non-empty string, unique within the table;
  `fields` is an open map of scalar values (`acc::Value`, the world's value tree). Null is a
  value in the table, but a field that is referenced by a channel, a transform, series or a
  filter leaf must be present and non-null in every row — a missing value is an error, never a
  silently dropped row.
- Every channel is `{field, scale}`; the scale type is declared, never inferred from the data:
  `linear`, `band`, `point`. `x` and `y` are required; `color`, `size` and `shape` are optional.
- Channel/scale compatibility: `x`/`y` allow `linear`, `band`, `point`; `color` allows `linear`
  and `band`; `size` allows `linear`; `shape` allows `band`. A `linear` scale requires numeric
  values in its field.
- `bar` requires a `band` scale on either `x` or `y` (a bar is a rect under a band scale).
- `series` is an explicit grouping: `{"field": "<name>"}`; it is validated like any other field
  reference.

**Transforms.** Closed set, internally tagged by `type`:

- `{"type": "filter", "predicate": ...}` — predicate tree tagged by `op`: `compare` (`field`,
  `cmp` in `eq|ne|lt|le|gt|ge`, non-null scalar `value`), `and`/`or` (non-empty `clauses`),
  `not` (`clause`). Leaf fields must exist in the current schema.
- `{"type": "sort", "keys": [{"field", "order": "asc"|"desc"}]}` — non-empty keys.
- `{"type": "aggregate", "group_by": [...], "ops": [{"op", "field", "as"}]}` — `op` in
  `count|sum|mean|min|max`; `field` is optional only for `count`; `sum` and `mean` require a
  numeric input; output columns are `group_by` plus every `as` name and must be unique. After
  `aggregate`, the field schema is the output columns — dropped input fields become unknown to
  later transforms and to the encoding.
- `{"type": "stack", "axis": "x"|"y"}` — the position channel on that axis must have a
  `linear` scale.
- `{"type": "dodge", "axis": "x"|"y"}` — the position channel on that axis must have a `band`
  or `point` scale.
- `{"type": "smooth", "field": "<name>"}` — the field must exist in the current schema.

**Validation.** `validate(&Spec) -> Result<(), ValidationErrors>` returns the complete list of
diagnostics in deterministic order (it does not stop at the first). A diagnostic is
`{path, code, message}`:

- `path` uses dotted keys and bracketed indices: `encoding.x.field`, `data.rows[2].id`,
  `transforms[0].ops[1].as`.
- `code` is a stable snake_case string (`empty_row_id`, `duplicate_row_id`, `row_fields_not_map`,
  `row_field_not_scalar`, `duplicate_row_field`, `non_finite_number`, `empty_field_name`,
  `unknown_field`, `field_missing_in_rows`, `field_has_null_values`, `scale_requires_numeric`,
  `scale_not_allowed`, `bar_needs_band_scale`, `empty_sort_keys`, `empty_aggregate_ops`,
  `empty_aggregate_output`, `duplicate_aggregate_output`, `aggregate_field_required`,
  `aggregate_requires_numeric`, `empty_predicate_clauses`, `literal_not_scalar`,
  `transform_axis_scale`).
- No data-dependent default is applied silently: transforms and encoding are validated against an
  evolving field schema (rows → transforms → encoding/series), and every referenced field must be
  complete and non-null.

**Schema and JSON shape.** The same Rust declaration derives serde `Serialize`/`Deserialize` (fixing
the JSON shape) and, behind the `schema` feature, `schemars::JsonSchema`; `fof::spec_schema()`
returns the JSON Schema of `Spec`. The default build has no JSON dependency; `acc::Value` is the
only open value tree (row fields, filter literals).

## Consequences

- Specs are self-contained: a JSON document carries the rows it draws. A separate data seam
  (M3) will add row deltas later without changing the encoding semantics.
- Every closed vocabulary is a Rust enum; misspellings fail at parse time, and semantic mistakes
  (unknown fields, wrong scale for a channel or mark, missing aggregate input) fail validation
  with a path and a code.
- The JSON text carrier (direct text ↔ bytes through acc's converters) and the acc binary carrier
  land with the carrier milestones; the typed declaration and its JSON shape are settled here.
