# 0112 — acc data carries a TypedRecords schema; JSON data is columnar

Status: **Accepted** (2026-12-29).

## Context

`Data` was `{ rows: Vec<Row> }` with `Row { id: String, fields: acc::Value }`. JSON repeated `id`, `fields` and every field name on every row, which is wasteful for the LLM-facing carrier. The acc carrier encoded the whole `Spec` with the closed `AccWire` layer; `Row.fields` is an `acc::Value`, so the mapping in `carrier.rs` turned it into `Spec::Variant`: every row was a self-describing map with inline field names and a type tag on every cell. The schema was not embedded anywhere, even though acc already has `TypedRecords` (schema header + typed row cells) specifically for schema-bearing record batches.

The two carriers also had no declared preference: `json` and `acc-carrier` were both optional features, so callers could not tell which form is the default wire.

## Decision

Make acc the preferred carrier and make JSON the optional fallback. Core `Data` and acc `TypedRecords` stay row-oriented: `TypedRecords` is a schema header plus row struct documents. JSON is the only columnar carrier.

### acc

- Enable `acc-carrier` by default (`default = ["acc-carrier"]`); keep JSON behind the optional `json` feature.
- Encode `Data` as an acc `TypedRecords` batch. The schema header is always:
  `struct { id: str, fields: struct { <column>: <type>, ... } }`.
- Keep `id` at the top level and the columns inside a nested `fields` struct. This preserves the row-identity namespace: a data field may itself be named `id` without colliding with the row id. The nested `fields` schema field is written once in the header, never in rows.
- Rows are positional struct documents. Field names and per-cell type tags do not repeat in the rows. Missing values mark the corresponding schema field optional (absent in the row document, absent after decoding).
- Column type inference from the rows: a column whose present non-null values are all `Bool`, all `Int`, all `Uint`, all `Float`, or all `Str` uses `bool`/`i64`/`u64`/`f64`/`str`. A column that mixes kinds or contains an explicit `Value::Null` uses `variant` for that column, which preserves the exact value tree and the difference between an absent cell and an explicit null. Missing cells alone do not force `variant`; they make a typed column optional.
- `Data::encode` and `Data::decode` are manual `acc::Encode` / `acc::Decode` impls (not derived from `AccWire`). The static `Schema` descriptor of `Data` describes the columnar JSON shape (`{ ids: list<str>, columns: map<list<variant>> }`) for the `acc_typed_spec()` JSON bridge; the acc data wire itself carries the dynamic `TypedRecords` schema.
- `DataDelta` remains row-shaped (`append`/`update` rows): it is a patch list, not a dataset transfer, and its rows are already small. The schema overhead of a typed batch would dominate tiny deltas.

### JSON

- Serialize `Data` as `{ "ids": [...], "columns": { "<field>": [values...] } }`: `ids` fixes row order and every column array is parallel to it. Each field name appears once, not once per row.
- Missing cells and explicit nulls both serialize as JSON `null`, so JSON is lossy for that distinction; validation already treats absent and null values as incomplete on referenced fields. The decoder rejects column arrays whose length differs from `ids`.
- The decoder accepts the legacy `{ "rows": [ { "id": ..., "fields": {...} } ] }` shape as migration input. Serialization is always columnar.
- Update the shipped `examples/*.json` and the README example to the columnar shape, and document why the columnar form exists.

## Consequences

- acc data bytes now contain field names and column types once in the `TypedRecords` header; repeated rows carry only values and presence bits. The schema-aware decoder reconstructs `Row.fields` maps for the engine.
- Mixed-type or explicitly nullable columns still pay the `variant` layer per cell. This is the price of preserving exact value kinds and null versus missing; homogeneous non-null columns get the full typed-cell savings.
- JSON payloads are smaller and self-describing per column at the cost of flattening rows into parallel arrays and normalizing missing to null. Hosts that parse JSON need the new shape; legacy row input keeps old fixtures loading during migration.
- `Data` no longer derives `Serialize`, `Deserialize`, or `AccWire`; it has explicit implementations in `data_serde.rs` and `data_acc.rs`. `Row` keeps its row serde and `AccWire` derives for `DataDelta` and legacy input.
- `acc_typed_spec()` describes the columnar JSON shape so the acc JSON bridge stays in sync with what `spec_to_json` / `data_to_json` emit. The actual acc data wire is validated by the `TypedRecords` schema itself.
- The Addon table view receives columnar JSON data from the host; the browser module converts it to its internal row list at the mount/update boundary.
- The `json` feature remains an optional compatibility/debugging carrier; acc is the default runtime form.
- The core row model matches `TypedRecords` row orientation; only JSON performs the row-to-column transpose at its carrier boundary.
