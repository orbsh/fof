//! Tests for the thin Leptos workspace adapter.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use fof::{Data, Row, SelectionMode, Value, WorkspaceAction, WorkspaceState};
use fof_leptos::WorkspaceSignal;
use leptos::prelude::Get;
use leptos::reactive::owner::Owner;

fn data() -> Data {
    Data {
        rows: vec![
            Row {
                id: "a".to_string(),
                fields: Value::Map(vec![("value".to_string(), Value::Int(1))]),
            },
            Row {
                id: "b".to_string(),
                fields: Value::Map(vec![("value".to_string(), Value::Int(2))]),
            },
        ],
    }
}

#[test]
fn workspace_signal_dispatches_actions_and_builds_table_model() {
    Owner::new().with(|| {
        let signal = WorkspaceSignal::new(WorkspaceState::new(data()));
        assert_eq!(signal.state().get().selection, Vec::<String>::new());
        signal
            .dispatch(WorkspaceAction::SelectRows {
                ids: vec!["a".to_string(), "b".to_string()],
                mode: SelectionMode::Add,
            })
            .unwrap();
        assert_eq!(signal.state().get().selection, vec!["a", "b"]);
        assert!(!signal.effects().get().is_empty());
        let model = signal.table_model(&fof::TableViewState::default());
        assert_eq!(model.rows.len(), 2);
        assert!(model.rows.iter().all(|row| row.selected));
    });
}
