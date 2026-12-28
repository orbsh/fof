//! V2-4 workspace/table model tests: linked state, projection/sort/page/filter and edits.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Predicate, Row, RowPage, SortKey, SortOrder, Spec, TableQuery, TableSource, Value,
    WorkspaceAction, WorkspaceEffect, WorkspaceState,
};
use serde_json::json;

fn data() -> fof::Data {
    serde_json::from_value(json!({
        "rows": [
            {"id": "a", "fields": {"dept": "A", "sales": 10}},
            {"id": "b", "fields": {"dept": "B", "sales": 30}},
            {"id": "c", "fields": {"dept": "A", "sales": 20}}
        ]
    }))
    .unwrap()
}

fn predicate(value: serde_json::Value) -> Predicate {
    serde_json::from_value(value).unwrap()
}

#[test]
fn table_projection_sort_paging_and_selection_are_linked() {
    let mut state = WorkspaceState::new(data());
    assert_eq!(state.table_model().columns, vec!["dept", "sales"]);
    assert_eq!(state.table_model().total_rows, 3);

    let update = state
        .reduce(WorkspaceAction::SetTablePageSize { page_size: 2 })
        .unwrap();
    assert_eq!(update.effects, vec![WorkspaceEffect::TableViewChanged]);
    state = update.state;
    let first_page = state.table_model();
    assert_eq!(first_page.total_pages, 2);
    assert_eq!(first_page.rows.len(), 2);
    assert_eq!(first_page.rows[0].id, "a");

    let update = state
        .reduce(WorkspaceAction::SetSelection {
            ids: vec!["b".into(), "b".into()],
        })
        .unwrap();
    assert_eq!(update.effects, vec![WorkspaceEffect::SelectionChanged]);
    state = update.state;
    assert_eq!(state.selection, vec!["b"]);

    let update = state
        .reduce(WorkspaceAction::SetTablePage { page: 1 })
        .unwrap();
    state = update.state;
    let second_page = state.table_model();
    assert_eq!(second_page.rows.len(), 1);
    assert_eq!(second_page.rows[0].id, "c");

    let update = state
        .reduce(WorkspaceAction::SetTableProjection {
            columns: vec!["sales".into()],
        })
        .unwrap();
    state = update.state;
    assert_eq!(state.table_model().columns, vec!["sales"]);

    let update = state
        .reduce(WorkspaceAction::SetTableSort {
            keys: vec![SortKey {
                field: "sales".into(),
                order: SortOrder::Desc,
            }],
        })
        .unwrap();
    state = update.state;
    assert_eq!(state.table.page, 0);
    let sorted = state.table_model();
    assert_eq!(sorted.total_pages, 2);
    assert_eq!(sorted.rows[0].id, "b");
    assert_eq!(sorted.rows[1].id, "c");
    assert_eq!(sorted.sort.len(), 1);
    assert_eq!(sorted.sort[0].field, "sales");

    assert_eq!(
        state
            .reduce(WorkspaceAction::SetTablePage { page: 1 })
            .unwrap()
            .state
            .table_model()
            .rows[0]
            .id,
        "a"
    );
}

#[test]
fn edit_cell_updates_table_and_chart_data() {
    let base: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": []},
        "mark": "bar",
        "encoding": {
            "x": {"field": "dept", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    let state = WorkspaceState::new(data());
    let update = state
        .reduce(WorkspaceAction::EditCell {
            row_id: "c".into(),
            field: "sales".into(),
            value: Value::Int(99),
        })
        .unwrap();
    assert_eq!(
        update.effects,
        vec![WorkspaceEffect::DataEdited {
            row_id: "c".into(),
            field: "sales".into()
        }]
    );
    let state = update.state;
    let table = state.table_model();
    let c = table.rows.iter().find(|row| row.id == "c").unwrap();
    assert_eq!(c.cells[1], fof::Datum::Number(99.0));
    let chart_spec = state.chart_spec(&base);
    assert_eq!(chart_spec.data.rows.len(), 3);
    assert_eq!(chart_spec.data.rows[2].id, "c");

    let error = state
        .reduce(WorkspaceAction::EditCell {
            row_id: "missing".into(),
            field: "sales".into(),
            value: Value::Int(1),
        })
        .unwrap_err();
    assert!(matches!(error, fof::WorkspaceError::RowNotFound(_)));
}

#[test]
fn shared_filter_links_chart_and_table_while_local_filter_lives_on_table() {
    let base: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": []},
        "mark": "bar",
        "encoding": {
            "x": {"field": "dept", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    let mut state = WorkspaceState::new(data());
    let shared = predicate(json!({"op": "compare", "field": "sales", "cmp": "ge", "value": 20}));
    state = state
        .reduce(WorkspaceAction::SetSharedFilter {
            predicate: Some(shared.clone()),
        })
        .unwrap()
        .state;
    assert_eq!(state.table_model().total_rows, 2);
    let chart = state.chart_spec(&base);
    assert_eq!(chart.transforms.len(), 1);
    assert!(matches!(chart.transforms[0], fof::Transform::Filter { .. }));

    let local = predicate(json!({"op": "compare", "field": "dept", "cmp": "eq", "value": "A"}));
    state = state
        .reduce(WorkspaceAction::SetTableFilter {
            predicate: Some(local),
        })
        .unwrap()
        .state;
    let table = state.table_model();
    assert_eq!(table.total_rows, 1);
    assert_eq!(table.rows[0].id, "c");
    assert_eq!(state.chart_spec(&base).transforms.len(), 1);

    let local_state = WorkspaceState {
        table: fof::TableViewState {
            local_filter: None,
            ..state.table.clone()
        },
        ..state.clone()
    };
    assert_eq!(local_state.table_model().total_rows, 2);
}

#[test]
fn table_sort_does_not_reorder_chart_rows() {
    let base: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": []},
        "mark": "line",
        "encoding": {
            "x": {"field": "dept", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    let state = WorkspaceState::new(data())
        .reduce(WorkspaceAction::SetTableSort {
            keys: vec![SortKey {
                field: "sales".into(),
                order: SortOrder::Desc,
            }],
        })
        .unwrap()
        .state;
    assert_eq!(state.table_model().rows[0].id, "b");
    let chart = state.chart_spec(&base);
    let ids: Vec<&str> = chart.data.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c"]);
}

#[test]
fn clear_selection_and_hover_share_one_state() {
    let state = WorkspaceState::new(data());
    let state = state
        .reduce(WorkspaceAction::SetSelection {
            ids: vec!["a".into(), "b".into()],
        })
        .unwrap()
        .state;
    let state = state
        .reduce(WorkspaceAction::SetHover {
            id: Some("c".into()),
        })
        .unwrap()
        .state;
    let reader = state.chart_reader_state(&fof::ReaderState::default());
    assert_eq!(reader.selection, vec!["a", "b"]);
    assert_eq!(reader.hover.as_deref(), Some("c"));
    let state = state.reduce(WorkspaceAction::ClearSelection).unwrap().state;
    assert!(state.selection.is_empty());
    assert_eq!(state.hover, None);
    assert_eq!(
        state
            .chart_reader_state(&fof::ReaderState::default())
            .selection,
        Vec::<String>::new()
    );
}

#[test]
fn select_rows_modes_compose_shared_selection() {
    use fof::{Data, Row, SelectionMode, Value, WorkspaceAction, WorkspaceEffect, WorkspaceState};
    let data = Data {
        rows: vec![Row {
            id: "a".to_string(),
            fields: Value::Map(vec![]),
        }],
    };
    let state = WorkspaceState::new(data);
    let update = state
        .reduce(WorkspaceAction::SelectRows {
            ids: vec!["a".to_string(), "b".to_string()],
            mode: SelectionMode::Add,
        })
        .unwrap();
    assert_eq!(update.state.selection, vec!["a", "b"]);
    assert!(update.effects.contains(&WorkspaceEffect::SelectionChanged));
    let update = update
        .state
        .reduce(WorkspaceAction::SelectRows {
            ids: vec!["a".to_string()],
            mode: SelectionMode::Toggle,
        })
        .unwrap();
    assert_eq!(update.state.selection, vec!["b"]);
    let update = update
        .state
        .reduce(WorkspaceAction::SelectRows {
            ids: vec!["c".to_string()],
            mode: SelectionMode::Replace,
        })
        .unwrap();
    assert_eq!(update.state.selection, vec!["c"]);
}

#[test]
fn workspace_action_roundtrips_json_for_wasi_hosts() {
    use fof::{SelectionMode, WorkspaceAction};
    let action: WorkspaceAction = serde_json::from_value(json!({
        "select_rows": {"ids": ["a", "b"], "mode": "toggle"}
    }))
    .unwrap();
    assert_eq!(
        action,
        WorkspaceAction::SelectRows {
            ids: vec!["a".to_string(), "b".to_string()],
            mode: SelectionMode::Toggle,
        }
    );
    let value = serde_json::to_value(&action).unwrap();
    assert_eq!(
        value,
        json!({"select_rows": {"ids": ["a", "b"], "mode": "toggle"}})
    );
}

#[test]
fn shared_color_scheme_lives_in_workspace_state() {
    use fof::{ColorScheme, Data, Row, Value, WorkspaceAction, WorkspaceEffect, WorkspaceState};
    let data = Data {
        rows: vec![Row {
            id: "a".to_string(),
            fields: Value::Map(vec![]),
        }],
    };
    let state = WorkspaceState::new(data);
    assert_eq!(state.color_scheme, ColorScheme::morandi());
    let mut scheme = ColorScheme::morandi();
    scheme.lightness = 0.6;
    let update = state
        .reduce(WorkspaceAction::SetColorScheme {
            scheme: scheme.clone(),
        })
        .unwrap();
    assert_eq!(update.state.color_scheme, scheme);
    assert!(
        update
            .effects
            .contains(&WorkspaceEffect::ColorSchemeChanged)
    );
    let noop = update
        .state
        .reduce(WorkspaceAction::SetColorScheme {
            scheme: scheme.clone(),
        })
        .unwrap();
    assert!(!noop.effects.contains(&WorkspaceEffect::ColorSchemeChanged));
    let invalid = scheme.clone().with_lightness(2.0);
    let rejected = update
        .state
        .reduce(WorkspaceAction::SetColorScheme { scheme: invalid });
    assert!(rejected.is_err());
    assert_eq!(update.state.color_scheme, scheme);
}

#[test]
fn overlay_events_feed_back_into_workspace_state() {
    use fof::{Data, OverlayEvent, Row, Value, WorkspaceAction, WorkspaceEffect, WorkspaceState};
    let data = Data {
        rows: vec![
            Row {
                id: "a".to_string(),
                fields: Value::Map(vec![]),
            },
            Row {
                id: "b".to_string(),
                fields: Value::Map(vec![]),
            },
        ],
    };
    let state = WorkspaceState::new(data);
    let mut event = OverlayEvent::new("slot-1", "select");
    event.row_id = Some("a".to_string());
    let update = state
        .reduce(WorkspaceAction::OverlayEvent { event })
        .unwrap();
    assert_eq!(update.state.selection, vec!["a".to_string()]);
    assert!(update.effects.contains(&WorkspaceEffect::SelectionChanged));
    assert!(update.effects.contains(&WorkspaceEffect::Overlay {
        slot_id: "slot-1".to_string(),
        kind: "select".to_string(),
    }));
    let mut hover = OverlayEvent::new("slot-2", "hover");
    hover.row_id = Some("b".to_string());
    let update = update
        .state
        .reduce(WorkspaceAction::OverlayEvent { event: hover })
        .unwrap();
    assert_eq!(update.state.hover.as_deref(), Some("b"));
    let mut toggle = OverlayEvent::new("slot-1", "toggle");
    toggle.row_id = Some("a".to_string());
    let update = update
        .state
        .reduce(WorkspaceAction::OverlayEvent { event: toggle })
        .unwrap();
    assert!(update.state.selection.is_empty());
}

#[test]
fn apply_delta_updates_shared_data_and_prunes_deleted_selection() {
    use fof::{Data, DataDelta, Row, Value, WorkspaceAction, WorkspaceEffect, WorkspaceState};
    let map = |pairs: Vec<(&str, Value)>| {
        Value::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    };
    let data = Data {
        rows: vec![
            Row {
                id: "a".to_string(),
                fields: map(vec![("value", Value::Int(1))]),
            },
            Row {
                id: "b".to_string(),
                fields: map(vec![("value", Value::Int(2))]),
            },
        ],
    };
    let state = WorkspaceState::new(data);
    let selected = state
        .reduce(WorkspaceAction::SetSelection {
            ids: vec!["a".to_string(), "b".to_string()],
        })
        .unwrap()
        .state;
    let update = selected
        .reduce(WorkspaceAction::ApplyDelta {
            delta: DataDelta {
                append: vec![Row {
                    id: "c".to_string(),
                    fields: map(vec![("value", Value::Int(3))]),
                }],
                update: vec![Row {
                    id: "a".to_string(),
                    fields: map(vec![("value", Value::Int(10))]),
                }],
                remove: vec!["b".to_string()],
            },
        })
        .unwrap();
    assert_eq!(update.state.data.rows.len(), 2);
    assert_eq!(update.state.selection, vec!["a".to_string()]);
    assert!(update.effects.contains(&WorkspaceEffect::DataChanged));
    assert!(update.effects.contains(&WorkspaceEffect::SelectionChanged));
    let rejected = update.state.reduce(WorkspaceAction::ApplyDelta {
        delta: DataDelta {
            append: vec![Row {
                id: "a".to_string(),
                fields: map(vec![("value", Value::Int(99))]),
            }],
            ..DataDelta::default()
        },
    });
    assert!(rejected.is_err());
    assert_eq!(update.state.data.rows.len(), 2);
}

struct InMemorySource {
    rows: Vec<Row>,
}

impl TableSource for InMemorySource {
    type Error = std::convert::Infallible;

    fn fetch_page(&self, query: &TableQuery) -> Result<RowPage, Self::Error> {
        Ok(RowPage {
            rows: self.rows.clone(),
            total_rows: self.rows.len(),
            page: query.page,
            page_size: query.page_size,
            revision: Some("r1".to_string()),
        })
    }
}

#[test]
fn table_source_seam_returns_pages_for_queries() {
    let source = InMemorySource {
        rows: vec![Row {
            id: "a".to_string(),
            fields: Value::Map(vec![]),
        }],
    };
    let query = TableQuery {
        shared_filter: None,
        local_filter: None,
        sort: vec![],
        columns: vec![],
        page: 1,
        page_size: 10,
    };
    let page = source.fetch_page(&query).unwrap();
    assert_eq!(page.page, 1);
    assert_eq!(page.total_rows, 1);
    assert_eq!(page.rows[0].id, "a");
    assert_eq!(page.revision.as_deref(), Some("r1"));
}

#[test]
fn presentation_and_brush_choices_flow_into_reader_state() {
    use fof::{
        Brush, Coordinate, Data, LayoutAxis, ReaderState, Row, Value, WorkspaceAction,
        WorkspaceEffect, WorkspaceState,
    };
    let state = WorkspaceState::new(Data {
        rows: vec![Row {
            id: "a".to_string(),
            fields: Value::Map(vec![]),
        }],
    });
    let state = state
        .reduce(WorkspaceAction::SetCoordinate {
            coordinate: Some(Coordinate::Polar),
        })
        .unwrap();
    assert!(
        state
            .effects
            .contains(&WorkspaceEffect::PresentationChanged)
    );
    let state = state
        .state
        .reduce(WorkspaceAction::ToggleSeries {
            series: "s1".to_string(),
        })
        .unwrap();
    assert!(state.effects.contains(&WorkspaceEffect::LegendToggled {
        series: "s1".to_string(),
        hidden: true,
    }));
    let state = state
        .state
        .reduce(WorkspaceAction::SetBrush {
            brush: Some(Brush {
                axis: LayoutAxis::X,
                min: 1.0,
                max: 5.0,
            }),
        })
        .unwrap();
    assert!(state.effects.contains(&WorkspaceEffect::BrushChanged));
    let reader = state.state.chart_reader_state(&ReaderState::default());
    assert_eq!(reader.coordinate, Some(Coordinate::Polar));
    assert_eq!(reader.hidden_series, vec!["s1".to_string()]);
    assert_eq!(reader.brush.unwrap().max, 5.0);
    let toggled = state
        .state
        .reduce(WorkspaceAction::ToggleSeries {
            series: "s1".to_string(),
        })
        .unwrap();
    assert_eq!(toggled.state.hidden_series, Vec::<String>::new());
}

#[test]
fn chart_view_binds_spec_and_reader_together() {
    let base: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": []},
        "mark": "bar",
        "encoding": {"x": {"field": "dept", "scale": "band"}, "y": {"field": "sales", "scale": "linear"}}
    }))
    .unwrap();
    let state = WorkspaceState::new(data())
        .reduce(WorkspaceAction::SetSelection {
            ids: vec!["b".to_string()],
        })
        .unwrap()
        .state;
    let view = state.chart_view(&base, &fof::ReaderState::default());
    assert_eq!(view.spec.data.rows.len(), 3);
    assert_eq!(view.reader.selection, vec!["b".to_string()]);
}

#[test]
fn local_data_implements_table_source_paging_and_sorting() {
    let data = data();
    let query = TableQuery {
        shared_filter: Some(
            serde_json::from_value(json!({
                "op": "compare", "field": "sales", "cmp": "ge", "value": 20
            }))
            .unwrap(),
        ),
        local_filter: None,
        sort: vec![SortKey {
            field: "sales".to_string(),
            order: SortOrder::Desc,
        }],
        columns: vec![],
        page: 0,
        page_size: 1,
    };
    let page = data.fetch_page(&query).unwrap();
    assert_eq!(page.total_rows, 2);
    assert_eq!(page.rows.len(), 1);
    assert_eq!(page.rows[0].id, "b");
    let next = data.fetch_page(&TableQuery { page: 1, ..query }).unwrap();
    assert_eq!(next.rows[0].id, "c");
    assert_eq!(next.page, 1);
}

#[test]
fn workspace_colour_controls_override_and_tune_shared_scheme() {
    use fof::{Color, ColorScheme, WorkspaceAction, WorkspaceEffect, WorkspaceState};
    let state = WorkspaceState::new(data());
    let updated = state
        .reduce(WorkspaceAction::SetColorOverride {
            category: "A".to_string(),
            color: Some(Color::rgb(1, 2, 3)),
        })
        .unwrap();
    assert!(
        updated
            .effects
            .contains(&WorkspaceEffect::ColorSchemeChanged)
    );
    assert_eq!(
        updated.state.color_scheme.overrides.get("A"),
        Some(&Color::rgb(1, 2, 3))
    );
    let tuned = updated
        .state
        .reduce(WorkspaceAction::SetColorParams {
            lightness: Some(0.72),
            chroma: None,
        })
        .unwrap();
    assert!(tuned.effects.contains(&WorkspaceEffect::ColorSchemeChanged));
    assert!((tuned.state.color_scheme.lightness - 0.72).abs() < 1e-9);
    let cleared = tuned
        .state
        .reduce(WorkspaceAction::SetColorOverride {
            category: "A".to_string(),
            color: None,
        })
        .unwrap();
    assert!(!cleared.state.color_scheme.overrides.contains_key("A"));
    assert_eq!(cleared.state.color_scheme, {
        let mut expected = ColorScheme::morandi();
        expected.lightness = 0.72;
        expected
    });
    let rejected = tuned.state.reduce(WorkspaceAction::SetColorParams {
        lightness: Some(2.0),
        chroma: None,
    });
    assert!(rejected.is_err());
}

fn style() -> fof::Style {
    fof::Style {
        font_family: "Test Sans".to_string(),
        font_size: 12.0,
        text_color: fof::Color::rgb(20, 20, 20),
        axis_color: fof::Color::rgb(100, 100, 100),
        axis_width: 1.0,
        tick_length: 4.0,
        label_gap: 5.0,
        series_colors: vec![fof::Color::rgb(30, 80, 200)],
        stroke_width: 2.0,
        point_radius: 4.0,
        size_range: (3.0, 9.0),
        grid_color: None,
        grid_width: 1.0,
        donut_hole: 0.0,
        sequential_colors: None,
        background: None,
        selection_color: None,
        hover_color: None,
        focus_color: None,
        color_scheme: None,
    }
}

#[test]
fn workspace_builds_bound_scene_and_overlay_slots() {
    let base: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": []},
        "mark": "bar",
        "encoding": {
            "x": {"field": "dept", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    let state = WorkspaceState::new(data());
    let view = fof::View {
        width: 320.0,
        height: 200.0,
        margin: fof::Margin {
            top: 10.0,
            right: 10.0,
            bottom: 20.0,
            left: 30.0,
        },
    };
    let scene = state
        .chart_scene(&base, &fof::ReaderState::default(), &view, &style())
        .unwrap();
    assert!(!scene.marks.is_empty());
    let standalone = state
        .chart_view(&base, &fof::ReaderState::default())
        .build_scene(&view, &style())
        .unwrap();
    assert_eq!(standalone.marks.len(), scene.marks.len());
    let slots = state
        .overlay_slots(&base, &fof::ReaderState::default(), &view, &style())
        .unwrap();
    assert_eq!(slots.len(), scene.marks.len());
    assert!(slots.iter().any(|slot| slot.row_id.is_some()));
}

#[test]
fn set_data_replaces_dataset_and_prunes_missing_selection() {
    let state = WorkspaceState::new(data())
        .reduce(WorkspaceAction::SetSelection {
            ids: vec!["a".to_string(), "z".to_string()],
        })
        .unwrap()
        .state
        .reduce(WorkspaceAction::SetHover {
            id: Some("z".to_string()),
        })
        .unwrap()
        .state;
    let replacement: fof::Data = serde_json::from_value(json!({
        "rows": [
            {"id": "z", "fields": {"dept": "D", "sales": 9}}
        ]
    }))
    .unwrap();
    let update = state
        .reduce(WorkspaceAction::SetData { data: replacement })
        .unwrap();
    assert_eq!(update.state.data.rows.len(), 1);
    assert_eq!(update.state.selection, vec!["z".to_string()]);
    assert_eq!(update.state.hover.as_deref(), Some("z"));
    assert!(update.effects.contains(&WorkspaceEffect::DataChanged));
    assert!(update.effects.contains(&WorkspaceEffect::SelectionChanged));
    let same = update
        .state
        .reduce(WorkspaceAction::SetData {
            data: update.state.data.clone(),
        })
        .unwrap();
    assert!(same.effects.is_empty());
}

#[test]
fn controls_derive_from_shared_state_and_track_external_changes() {
    let base: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": []},
        "series": {"field": "dept"},
        "mark": "bar",
        "encoding": {
            "x": {"field": "dept", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "dept", "scale": "band"}
        }
    }))
    .unwrap();
    let reader = fof::ReaderState::default();
    let mut state = WorkspaceState::new(data());
    let initial = state.controls(&base, &reader).unwrap();
    assert_eq!(initial.coordinate.value, fof::Coordinate::Cartesian);
    assert_eq!(initial.mark.value, fof::Mark::Bar);
    assert_eq!(initial.stack.value, fof::StackMode::Off);
    assert_eq!(initial.categories.len(), 2);
    assert!(!initial.categories[0].overridden);
    assert!(initial.legend.iter().all(|entry| !entry.hidden));

    for action in [
        WorkspaceAction::SetCoordinate {
            coordinate: Some(fof::Coordinate::Polar),
        },
        WorkspaceAction::SetMark {
            mark: Some(fof::Mark::Line),
        },
        WorkspaceAction::SetStack {
            stack: Some(fof::StackMode::Y),
        },
        WorkspaceAction::SetColorParams {
            lightness: Some(0.72),
            chroma: Some(0.1),
        },
        WorkspaceAction::SetColorOverride {
            category: "A".to_string(),
            color: Some(fof::Color::rgb(1, 2, 3)),
        },
        WorkspaceAction::ToggleSeries {
            series: "B".to_string(),
        },
    ] {
        state = state.reduce(action).unwrap().state;
    }
    let next = state.controls(&base, &reader).unwrap();
    assert_eq!(next.coordinate.value, fof::Coordinate::Polar);
    assert!(
        next.coordinate
            .options
            .iter()
            .any(|option| option.selected && option.value == fof::Coordinate::Polar)
    );
    assert_eq!(next.mark.value, fof::Mark::Line);
    assert_eq!(next.stack.value, fof::StackMode::Y);
    assert!((next.lightness.value - 0.72).abs() < 1e-9);
    assert!((next.chroma.value - 0.1).abs() < 1e-9);
    let pinned = next
        .categories
        .iter()
        .find(|control| control.category == "A")
        .unwrap();
    assert!(pinned.overridden);
    assert_eq!(pinned.color, fof::Color::rgb(1, 2, 3));
    assert!(
        next.legend
            .iter()
            .any(|entry| entry.series == "B" && entry.hidden)
    );
}

#[test]
fn controls_include_discrete_colour_categories_without_series() {
    let base: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": []},
        "mark": "bar",
        "encoding": {
            "x": {"field": "dept", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "dept", "scale": "band"}
        }
    }))
    .unwrap();
    let state = WorkspaceState::new(data());
    let controls = state.controls(&base, &fof::ReaderState::default()).unwrap();
    assert_eq!(
        controls
            .categories
            .iter()
            .map(|control| control.category.as_str())
            .collect::<Vec<_>>(),
        vec!["A", "B"]
    );
    assert_eq!(controls.legend.len(), 2);
    let mut standalone_spec = base.clone();
    standalone_spec.data = data();
    let standalone = fof::ChartControls::for_spec(
        &standalone_spec,
        &fof::ReaderState::default(),
        &fof::ColorScheme::morandi(),
    )
    .unwrap();
    assert_eq!(standalone.categories.len(), 2);
    assert_eq!(standalone.mark.value, fof::Mark::Bar);
}

#[test]
fn remote_table_model_applies_projection_selection_and_revision() {
    let source = InMemorySource {
        rows: vec![Row {
            id: "a".to_string(),
            fields: Value::Map(vec![
                ("dept".to_string(), Value::Str("A".to_string())),
                ("sales".to_string(), Value::Float(10.0)),
            ]),
        }],
    };
    let state = WorkspaceState::new(data())
        .reduce(WorkspaceAction::SetSelection {
            ids: vec!["a".to_string()],
        })
        .unwrap()
        .state
        .reduce(WorkspaceAction::SetTableProjection {
            columns: vec!["sales".to_string()],
        })
        .unwrap()
        .state;
    let model = state.remote_table_model(&source).unwrap();
    assert_eq!(model.columns, vec!["sales".to_string()]);
    assert_eq!(model.total_rows, 1);
    assert_eq!(model.rows.len(), 1);
    assert_eq!(model.rows[0].cells[0].as_number(), Some(10.0));
    assert!(model.rows[0].selected);
    assert_eq!(model.revision.as_deref(), Some("r1"));
}

#[test]
fn controls_only_offer_presentation_choices() {
    let base: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": []},
        "series": {"field": "dept"},
        "presentation": {"coordinates": ["polar"], "marks": ["line"], "stack": ["y"]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "dept", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    let state = WorkspaceState::new(data());
    let controls = state.controls(&base, &fof::ReaderState::default()).unwrap();
    assert_eq!(controls.coordinate.options.len(), 2);
    assert!(
        controls
            .coordinate
            .options
            .iter()
            .any(|option| option.value == fof::Coordinate::Polar)
    );
    assert_eq!(controls.mark.options.len(), 2);
    assert!(
        controls
            .mark
            .options
            .iter()
            .any(|option| option.value == fof::Mark::Line)
    );
    assert_eq!(controls.stack.options.len(), 2);
    assert!(
        controls
            .stack
            .options
            .iter()
            .any(|option| option.value == fof::StackMode::Y)
    );
    let no_presentation: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": []},
        "series": {"field": "dept"},
        "mark": "bar",
        "encoding": {
            "x": {"field": "dept", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    let bare = WorkspaceState::new(data())
        .controls(&no_presentation, &fof::ReaderState::default())
        .unwrap();
    assert_eq!(bare.coordinate.options.len(), 1);
    assert_eq!(bare.mark.options.len(), 1);
}

#[test]
fn table_controls_describe_projection_sort_and_paging() {
    let state = WorkspaceState::new(data())
        .reduce(WorkspaceAction::SetTablePageSize { page_size: 2 })
        .unwrap()
        .state
        .reduce(WorkspaceAction::SetTableSort {
            keys: vec![SortKey {
                field: "sales".into(),
                order: SortOrder::Desc,
            }],
        })
        .unwrap()
        .state
        .reduce(WorkspaceAction::SetTableProjection {
            columns: vec!["sales".into()],
        })
        .unwrap()
        .state;
    let controls = state.table_controls();
    assert_eq!(controls.columns.len(), 2);
    let dept = controls
        .columns
        .iter()
        .find(|column| column.field == "dept")
        .unwrap();
    assert!(!dept.visible);
    assert!(dept.sort.is_none());
    let sales = controls
        .columns
        .iter()
        .find(|column| column.field == "sales")
        .unwrap();
    assert!(sales.visible);
    assert_eq!(sales.sort, Some(SortOrder::Desc));
    assert_eq!(controls.sort.len(), 1);
    assert_eq!(controls.page, 0);
    assert_eq!(controls.page_size, 2);
    assert!(controls.page_size_options.contains(&0));
    assert!(controls.page_size_options.contains(&2));
    assert_eq!(controls.total_rows, 3);
    assert_eq!(controls.total_pages, 2);
    assert!(controls.local_filter.is_none());
}

#[test]
fn table_page_scope_restricts_chart_to_current_page() {
    let mut state = WorkspaceState::new(data())
        .reduce(WorkspaceAction::SetTablePageSize { page_size: 2 })
        .unwrap()
        .state;
    let base: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": []},
        "mark": "bar",
        "encoding": {
            "x": {"field": "dept", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    assert_eq!(state.chart_spec(&base).data.rows.len(), 3);
    assert!(!state.table_controls().page_scope);
    let update = state
        .reduce(WorkspaceAction::SetTablePageScope { enabled: true })
        .unwrap();
    assert_eq!(update.effects, vec![WorkspaceEffect::TableViewChanged]);
    state = update.state;
    assert!(state.table_controls().page_scope);
    let scoped = state.chart_spec(&base);
    assert_eq!(scoped.data.rows.len(), 2);
    let ids: Vec<&str> = scoped.data.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b"]);
}

#[test]
fn table_model_marks_hovered_and_focused_rows() {
    let mut state = WorkspaceState::new(data());
    let update = state
        .reduce(WorkspaceAction::SetHover {
            id: Some("b".into()),
        })
        .unwrap();
    assert_eq!(update.effects, vec![WorkspaceEffect::SelectionChanged]);
    state = update.state;
    let update = state
        .reduce(WorkspaceAction::SetFocus {
            id: Some("c".into()),
        })
        .unwrap();
    assert_eq!(update.effects, vec![WorkspaceEffect::SelectionChanged]);
    state = update.state;
    let model = state.table_model();
    let by_id = |id: &str| model.rows.iter().find(|row| row.id == id).unwrap();
    assert!(by_id("b").hovered);
    assert!(by_id("c").focused);
    assert!(!by_id("a").hovered);
    assert!(!by_id("a").focused);
}
