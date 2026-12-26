//! v2 workspace/view-model foundation (PLAN-v2.md §4): shared data, selection, filter and
//! table/chart linkage with a deterministic `Action -> State + Effects` reducer.

use std::fmt;

use crate::color::ColorScheme;
use crate::overlay::OverlayEvent;
use crate::scene::Style;
use crate::spec::{Data, DataDelta, Predicate, SortKey, Spec, Transform, Value};
use crate::state::ReaderState;
use crate::table::{TableModel, TableQuery, TableViewState, build_table_model};
use serde::{Deserialize, Serialize};

/// Shared state for a chart and a table over the same dataset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceState {
    /// Source rows and their edits; both views derive from this.
    pub data: Data,
    /// Filter shared by chart and table.
    pub shared_filter: Option<Predicate>,
    /// Shared selected row ids.
    pub selection: Vec<String>,
    /// Shared hovered row id.
    pub hover: Option<String>,
    /// Shared focused row id.
    pub focus: Option<String>,
    /// Table-local projection, sort, paging and local filter.
    pub table: TableViewState,
    /// Shared global colour scheme (chart/legend/controls read this one value).
    #[serde(default = "ColorScheme::morandi")]
    pub color_scheme: ColorScheme,
}

impl WorkspaceState {
    pub fn new(data: Data) -> Self {
        Self {
            data,
            shared_filter: None,
            selection: Vec::new(),
            hover: None,
            focus: None,
            table: TableViewState::default(),
            color_scheme: ColorScheme::morandi(),
        }
    }

    /// Current table model (shared filter + table-local state + shared selection flags).
    pub fn table_model(&self) -> TableModel {
        build_table_model(
            &self.data,
            self.shared_filter.as_ref(),
            &self.table,
            &self.selection,
            self.hover.as_deref(),
            self.focus.as_deref(),
        )
    }

    /// Backend-facing table query for the current shared filter and table view state.
    pub fn table_query(&self) -> TableQuery {
        self.table.query(self.shared_filter.clone())
    }

    /// Clone a chart spec and bind it to this workspace's data and shared filter. Table-local
    /// sorting, paging and local filtering are intentionally not applied to the chart.
    pub fn chart_spec(&self, base: &Spec) -> Spec {
        let mut spec = base.clone();
        spec.data = self.data.clone();
        if let Some(predicate) = &self.shared_filter {
            let mut transforms = Vec::with_capacity(spec.transforms.len() + 1);
            transforms.push(Transform::Filter {
                predicate: predicate.clone(),
            });
            transforms.extend(spec.transforms);
            spec.transforms = transforms;
        }
        spec
    }

    /// Apply the shared colour scheme onto a base chart style without mutating the scheme.
    pub fn chart_style(&self, base: &Style) -> Style {
        let mut style = base.clone();
        style.color_scheme = Some(self.color_scheme.clone());
        style
    }

    /// Bind a base reader state to the shared selection/hover/focus.
    pub fn chart_reader_state(&self, base: &ReaderState) -> ReaderState {
        ReaderState {
            selection: self.selection.clone(),
            hover: self.hover.clone(),
            focus: self.focus.clone(),
            ..base.clone()
        }
    }

    /// Apply one workspace action, returning the next state and observable effects.
    pub fn reduce(&self, action: WorkspaceAction) -> Result<WorkspaceUpdate, WorkspaceError> {
        let mut next = self.clone();
        let mut effects = Vec::new();
        match action {
            WorkspaceAction::SetSelection { ids } => {
                let mut unique = Vec::new();
                for id in ids {
                    if !unique.iter().any(|existing| existing == &id) {
                        unique.push(id);
                    }
                }
                if unique != next.selection {
                    next.selection = unique;
                    effects.push(WorkspaceEffect::SelectionChanged);
                }
            }
            WorkspaceAction::SelectRows { ids, mode } => {
                let before = next.selection.clone();
                for id in ids {
                    let present = next.selection.iter().any(|existing| existing == &id);
                    match mode {
                        SelectionMode::Replace => {
                            next.selection.clear();
                            next.selection.push(id);
                        }
                        SelectionMode::Add => {
                            if !present {
                                next.selection.push(id);
                            }
                        }
                        SelectionMode::Toggle => {
                            if let Some(index) =
                                next.selection.iter().position(|existing| existing == &id)
                            {
                                next.selection.remove(index);
                            } else {
                                next.selection.push(id);
                            }
                        }
                    }
                }
                if next.selection != before {
                    effects.push(WorkspaceEffect::SelectionChanged);
                }
            }
            WorkspaceAction::ClearSelection => {
                if !next.selection.is_empty() || next.hover.is_some() || next.focus.is_some() {
                    next.selection.clear();
                    next.hover = None;
                    next.focus = None;
                    effects.push(WorkspaceEffect::SelectionChanged);
                }
            }
            WorkspaceAction::SetColorScheme { scheme } => {
                if next.color_scheme != scheme {
                    next.color_scheme = scheme;
                    effects.push(WorkspaceEffect::ColorSchemeChanged);
                }
            }
            WorkspaceAction::ApplyDelta { delta } => {
                if let Err(errors) = next.data.apply_delta(&delta) {
                    return Err(WorkspaceError::DeltaRejected(format!(
                        "{:?}",
                        errors.as_slice()
                    )));
                }
                let before_selection = next.selection.clone();
                next.selection
                    .retain(|id| next.data.rows.iter().any(|row| &row.id == id));
                if next
                    .hover
                    .as_ref()
                    .is_some_and(|id| !next.data.rows.iter().any(|row| &row.id == id))
                {
                    next.hover = None;
                }
                if next
                    .focus
                    .as_ref()
                    .is_some_and(|id| !next.data.rows.iter().any(|row| &row.id == id))
                {
                    next.focus = None;
                }
                if next.selection != before_selection {
                    effects.push(WorkspaceEffect::SelectionChanged);
                }
                effects.push(WorkspaceEffect::DataChanged);
            }
            WorkspaceAction::OverlayEvent { event } => {
                effects.push(WorkspaceEffect::Overlay {
                    slot_id: event.slot_id.clone(),
                    kind: event.kind.clone(),
                });
                match event.kind.as_str() {
                    "select"
                        if event.row_id.is_some()
                            && next.selection.as_slice()
                                != [event.row_id.as_deref().unwrap_or_default()] =>
                    {
                        next.selection = vec![event.row_id.unwrap_or_default()];
                        effects.push(WorkspaceEffect::SelectionChanged);
                    }
                    "toggle" => {
                        if let Some(row_id) = event.row_id {
                            if let Some(index) = next.selection.iter().position(|id| id == &row_id)
                            {
                                next.selection.remove(index);
                            } else {
                                next.selection.push(row_id);
                            }
                            effects.push(WorkspaceEffect::SelectionChanged);
                        }
                    }
                    "hover" if next.hover != event.row_id => {
                        next.hover = event.row_id;
                        effects.push(WorkspaceEffect::SelectionChanged);
                    }
                    "focus" if next.focus != event.row_id => {
                        next.focus = event.row_id;
                        effects.push(WorkspaceEffect::SelectionChanged);
                    }
                    _ => {}
                }
            }
            WorkspaceAction::SetHover { id } => {
                if next.hover != id {
                    next.hover = id;
                    effects.push(WorkspaceEffect::SelectionChanged);
                }
            }
            WorkspaceAction::SetFocus { id } => {
                if next.focus != id {
                    next.focus = id;
                    effects.push(WorkspaceEffect::SelectionChanged);
                }
            }
            WorkspaceAction::SetSharedFilter { predicate } => {
                if next.shared_filter != predicate {
                    next.shared_filter = predicate;
                    effects.push(WorkspaceEffect::FilterChanged);
                }
            }
            WorkspaceAction::SetTableFilter { predicate } => {
                if next.table.local_filter != predicate {
                    next.table.local_filter = predicate;
                    next.table.page = 0;
                    effects.push(WorkspaceEffect::TableViewChanged);
                }
            }
            WorkspaceAction::SetTableSort { keys } => {
                if next.table.sort != keys {
                    next.table.sort = keys;
                    next.table.page = 0;
                    effects.push(WorkspaceEffect::TableViewChanged);
                }
            }
            WorkspaceAction::SetTableProjection { columns } => {
                if next.table.columns != columns {
                    next.table.columns = columns;
                    effects.push(WorkspaceEffect::TableViewChanged);
                }
            }
            WorkspaceAction::SetTablePage { page } => {
                if next.table.page != page {
                    next.table.page = page;
                    effects.push(WorkspaceEffect::TableViewChanged);
                }
            }
            WorkspaceAction::SetTablePageSize { page_size } => {
                if next.table.page_size != page_size {
                    next.table.page_size = page_size;
                    next.table.page = 0;
                    effects.push(WorkspaceEffect::TableViewChanged);
                }
            }
            WorkspaceAction::EditCell {
                row_id,
                field,
                value,
            } => {
                let row = next
                    .data
                    .rows
                    .iter_mut()
                    .find(|row| row.id == row_id)
                    .ok_or_else(|| WorkspaceError::RowNotFound(row_id.clone()))?;
                let Value::Map(pairs) = &mut row.fields else {
                    return Err(WorkspaceError::RowFieldsNotMap(row_id.clone()));
                };
                if let Some((_, slot)) = pairs.iter_mut().find(|(key, _)| key == &field) {
                    *slot = value;
                } else {
                    pairs.push((field.clone(), value));
                }
                effects.push(WorkspaceEffect::DataEdited { row_id, field });
            }
        }
        Ok(WorkspaceUpdate {
            state: next,
            effects,
        })
    }
}

/// One reducible workspace command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceAction {
    SetSelection {
        ids: Vec<String>,
    },
    SelectRows {
        ids: Vec<String>,
        mode: SelectionMode,
    },
    ClearSelection,
    SetColorScheme {
        scheme: ColorScheme,
    },
    SetHover {
        id: Option<String>,
    },
    SetFocus {
        id: Option<String>,
    },
    SetSharedFilter {
        predicate: Option<Predicate>,
    },
    SetTableFilter {
        predicate: Option<Predicate>,
    },
    SetTableSort {
        keys: Vec<SortKey>,
    },
    SetTableProjection {
        columns: Vec<String>,
    },
    SetTablePage {
        page: usize,
    },
    SetTablePageSize {
        page_size: usize,
    },
    EditCell {
        row_id: String,
        field: String,
        value: Value,
    },
    /// A host-mounted overlay emitted an event back into the workspace reducer.
    OverlayEvent {
        event: OverlayEvent,
    },
    /// Apply an atomic data delta (append/update/remove) to the shared dataset.
    ApplyDelta {
        delta: DataDelta,
    },
}

/// Selection composition mode for [`WorkspaceAction::SelectRows`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionMode {
    Replace,
    Add,
    Toggle,
}

/// Observable results of an action; hosts may publish these or re-render on any state change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceEffect {
    SelectionChanged,
    FilterChanged,
    TableViewChanged,
    DataEdited { row_id: String, field: String },
    ColorSchemeChanged,
    Overlay { slot_id: String, kind: String },
    DataChanged,
}

/// Result of reducing one action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceUpdate {
    pub state: WorkspaceState,
    pub effects: Vec<WorkspaceEffect>,
}

/// Workspace action error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkspaceError {
    RowNotFound(String),
    RowFieldsNotMap(String),
    DeltaRejected(String),
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RowNotFound(id) => write!(f, "row {id:?} was not found"),
            Self::RowFieldsNotMap(id) => write!(f, "row {id:?} fields are not a map"),
            Self::DeltaRejected(message) => write!(f, "data delta rejected: {message}"),
        }
    }
}

impl std::error::Error for WorkspaceError {}
