//! Thin reactive adapter between FoF's pure v2 `WorkspaceState` reducer and Leptos signals.
//!
//! The core crate owns state shape, actions, effects and table models; this crate only wraps
//! that deterministic value in `RwSignal`s so Leptos components can read state and dispatch
//! actions without keeping a second copy of the workspace.

use fof::{
    ChartControls, ChartView, ReaderState, Spec, Style, TableControls, TableModel, TableViewState,
    WorkspaceAction, WorkspaceEffect, WorkspaceError, WorkspaceState, build_table_model,
};
use leptos::prelude::{Get, RwSignal, Set, Update};

/// Reactive handle around one `WorkspaceState` value and the effects produced by the last
/// dispatched action.
#[derive(Clone, Copy)]
pub struct WorkspaceSignal {
    state: RwSignal<WorkspaceState>,
    effects: RwSignal<Vec<WorkspaceEffect>>,
}

impl WorkspaceSignal {
    /// Create a signal pair from an initial workspace state. Must run inside a reactive owner.
    pub fn new(initial: WorkspaceState) -> Self {
        Self {
            state: RwSignal::new(initial),
            effects: RwSignal::new(Vec::new()),
        }
    }

    /// Reactive snapshot of the shared workspace state (chart + table + selection/hover).
    pub fn state(&self) -> RwSignal<WorkspaceState> {
        self.state
    }

    /// Effects emitted by the most recent successful action.
    pub fn effects(&self) -> RwSignal<Vec<WorkspaceEffect>> {
        self.effects
    }

    /// Dispatch one action through the pure core reducer and publish its effects.
    pub fn dispatch(&self, action: WorkspaceAction) -> Result<(), WorkspaceError> {
        let mut error = None;
        let mut emitted = Vec::new();
        self.state
            .update(|state| match state.reduce(action.clone()) {
                Ok(update) => {
                    *state = update.state;
                    emitted = update.effects;
                }
                Err(cause) => error = Some(cause),
            });
        if let Some(cause) = error {
            return Err(cause);
        }
        self.effects.set(emitted);
        Ok(())
    }

    /// Build the table model from the current shared state and a table-local view state.
    pub fn table_model(&self, view: &TableViewState) -> TableModel {
        let state = self.state.get();
        build_table_model(
            &state.data,
            state.shared_filter.as_ref(),
            view,
            &state.selection,
            state.hover.as_deref(),
            state.focus.as_deref(),
        )
    }

    /// Read a chart view bound to the current workspace state.
    pub fn chart_view(&self, base_spec: &Spec, base_reader: &ReaderState) -> ChartView {
        self.state.get().chart_view(base_spec, base_reader)
    }

    /// Read a chart style with the current shared colour scheme applied.
    pub fn chart_style(&self, base: &Style) -> Style {
        self.state.get().chart_style(base)
    }

    /// Read chart-embedded control descriptors bound to the current shared state.
    pub fn controls(&self, base_spec: &Spec, base_reader: &ReaderState) -> Option<ChartControls> {
        self.state.get().controls(base_spec, base_reader).ok()
    }

    /// Read table-side control descriptors bound to the current shared state.
    pub fn table_controls(&self) -> TableControls {
        self.state.get().table_controls()
    }

    /// Replace the shared state (for example after an external dataset revision).
    pub fn replace_state(&self, next: WorkspaceState) {
        self.state.set(next);
    }

    /// Clear the published effects list.
    pub fn clear_effects(&self) {
        self.effects.set(Vec::new());
    }
}
