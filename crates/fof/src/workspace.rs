//! v2 workspace/view-model foundation (PLAN-v2.md §4): shared data, selection, filter and
//! table/chart linkage with a deterministic `Action -> State + Effects` reducer.

use std::collections::BTreeSet;
use std::fmt;

use crate::color::{ColorScheme, ColorSchemeError};
use crate::controls::{ChartControls, TableColumnControl, TableControls};
use crate::overlay::{OverlayEvent, OverlaySlot, mark_overlay_slots};
use crate::scene::{Color, Scene, SceneError, Style, View, build_scene_with};
use crate::spec::{
    Coordinate, Data, DataDelta, Mark, Predicate, SortKey, Spec, StackMode, Transform, Value,
};
use crate::state::{AxisZoom, Brush, ReaderState};
use crate::table::{
    RowPage, TableModel, TableQuery, TableSource, TableViewState, build_table_model,
    first_appearance_columns, table_model_from_page,
};
use serde::{Deserialize, Serialize};

/// The chart side of a workspace view: bound spec plus bound reader state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartView {
    pub spec: Spec,
    pub reader: ReaderState,
}

impl ChartView {
    /// Build the scene for this bound chart view.
    pub fn build_scene(&self, view: &View, style: &Style) -> Result<Scene, SceneError> {
        build_scene_with(&self.spec, &self.spec.data, &self.reader, view, style)
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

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
    /// When true, the chart is restricted to the rows on the current table page.
    #[serde(default, skip_serializing_if = "is_false")]
    pub table_page_scope: bool,
    /// Shared global colour scheme (chart/legend/controls read this one value).
    #[serde(default = "ColorScheme::morandi")]
    pub color_scheme: ColorScheme,
    /// Shared presentation overrides: coordinate, mark and stack choices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinate: Option<Coordinate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<Mark>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<StackMode>,
    /// Shared reader fill toggle override (absent = mark default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<bool>,
    /// Shared reader stroke toggle override (absent = mark default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<bool>,
    /// Shared range brush on a linear position axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brush: Option<Brush>,
    /// Series labels hidden by legend toggles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_series: Vec<String>,
    /// Reader zoom on continuous chart axes (wheel zoom).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<AxisZoom>,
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
            table_page_scope: false,
            color_scheme: ColorScheme::morandi(),
            coordinate: None,
            mark: None,
            stack: None,
            fill: None,
            stroke: None,
            brush: None,
            hidden_series: Vec::new(),
            zoom: None,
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

    /// Build a rendered table model from one backend page, applying the workspace's shared
    /// selection/hover/focus and table-local projection/sort/state.
    pub fn table_model_from_page(&self, page: RowPage) -> TableModel {
        table_model_from_page(
            page,
            &self.table,
            &self.selection,
            self.hover.as_deref(),
            self.focus.as_deref(),
        )
    }

    /// Fetch one page from a remote [`TableSource`] and turn it into a rendered table model.
    pub fn remote_table_model<S: TableSource>(&self, source: &S) -> Result<TableModel, S::Error> {
        source
            .fetch_page(&self.table_query())
            .map(|page| self.table_model_from_page(page))
    }

    /// Clone a chart spec and bind it to this workspace's data and shared filter. Table-local
    /// sorting, paging and local filtering are only applied to the chart when page scope is on.
    pub fn chart_spec(&self, base: &Spec) -> Spec {
        let mut spec = base.clone();
        if self.table_page_scope {
            let page = self.table_model();
            let ids: BTreeSet<&str> = page.rows.iter().map(|row| row.id.as_str()).collect();
            spec.data = Data {
                rows: self
                    .data
                    .rows
                    .iter()
                    .filter(|row| ids.contains(row.id.as_str()))
                    .cloned()
                    .collect(),
            };
        } else {
            spec.data = self.data.clone();
        }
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
        style.color_scheme = self.color_scheme.clone();
        style
    }

    /// Remove selection/hover/focus ids that no longer exist in the current dataset.
    fn prune_missing_ids(&mut self) -> bool {
        let before_selection = self.selection.clone();
        let before_hover = self.hover.clone();
        let before_focus = self.focus.clone();
        self.selection
            .retain(|id| self.data.rows.iter().any(|row| &row.id == id));
        if self
            .hover
            .as_ref()
            .is_some_and(|id| !self.data.rows.iter().any(|row| &row.id == id))
        {
            self.hover = None;
        }
        if self
            .focus
            .as_ref()
            .is_some_and(|id| !self.data.rows.iter().any(|row| &row.id == id))
        {
            self.focus = None;
        }
        self.selection != before_selection
            || self.hover != before_hover
            || self.focus != before_focus
    }

    /// Table-side control descriptors derived from the table view state and current model.
    pub fn table_controls(&self) -> TableControls {
        let model = self.table_model();
        let columns = first_appearance_columns(&self.data)
            .into_iter()
            .map(|field| {
                let visible = self.table.columns.is_empty() || self.table.columns.contains(&field);
                let sort = self
                    .table
                    .sort
                    .iter()
                    .find(|key| key.field == field)
                    .map(|key| key.order);
                TableColumnControl {
                    field,
                    visible,
                    sort,
                }
            })
            .collect();
        let mut page_size_options = vec![10, 20, 50, 0];
        if !page_size_options.contains(&self.table.page_size) {
            page_size_options.push(self.table.page_size);
        }
        TableControls {
            columns,
            sort: self.table.sort.clone(),
            page: model.page,
            page_size: model.page_size,
            page_size_options,
            total_rows: model.total_rows,
            total_pages: model.total_pages,
            local_filter: self.table.local_filter.clone(),
            page_scope: self.table_page_scope,
        }
    }

    /// Build the fully bound chart scene for the current workspace state.
    pub fn chart_scene(
        &self,
        base_spec: &Spec,
        base_reader: &ReaderState,
        view: &View,
        base_style: &Style,
    ) -> Result<Scene, SceneError> {
        let chart = self.chart_view(base_spec, base_reader);
        build_scene_with(
            &chart.spec,
            &chart.spec.data,
            &chart.reader,
            view,
            &self.chart_style(base_style),
        )
    }

    /// Anchored overlay slots for the current bound chart scene.
    pub fn overlay_slots(
        &self,
        base_spec: &Spec,
        base_reader: &ReaderState,
        view: &View,
        base_style: &Style,
    ) -> Result<Vec<OverlaySlot>, SceneError> {
        Ok(mark_overlay_slots(&self.chart_scene(
            base_spec,
            base_reader,
            view,
            base_style,
        )?))
    }

    /// Build a chart view (spec bound to workspace data/filter + reader state bound to shared
    /// selection/hover/focus/presentation) from caller-supplied base values.
    pub fn chart_view(&self, base_spec: &Spec, base_reader: &ReaderState) -> ChartView {
        ChartView {
            spec: self.chart_spec(base_spec),
            reader: self.chart_reader_state(base_reader),
        }
    }

    /// Chart-embedded control descriptors derived from the shared workspace state plus the
    /// base spec/reader. Hosts render these directly and dispatch the corresponding actions;
    /// external state changes appear in the next snapshot without a parallel control copy.
    pub fn controls(
        &self,
        base_spec: &Spec,
        base_reader: &ReaderState,
    ) -> Result<ChartControls, ColorSchemeError> {
        let coordinate = self
            .coordinate
            .or(base_reader.coordinate)
            .unwrap_or(base_spec.coordinate);
        let mark = self.mark.or(base_reader.mark).unwrap_or(base_spec.mark);
        let stack = self.stack.or(base_reader.stack).unwrap_or(StackMode::Off);
        let fill = self
            .fill
            .or(base_reader.fill)
            .unwrap_or_else(|| base_spec.default_fill(mark));
        let stroke = self
            .stroke
            .or(base_reader.stroke)
            .unwrap_or_else(|| base_spec.default_stroke(mark));
        let hidden = if self.hidden_series.is_empty() {
            base_reader.hidden_series.clone()
        } else {
            self.hidden_series.clone()
        };
        let categories = crate::controls::category_names(base_spec, &self.data);
        ChartControls::build(
            coordinate,
            mark,
            stack,
            (fill, stroke),
            &self.color_scheme,
            categories,
            &hidden,
        )
    }

    /// Bind a base reader state to the shared selection/hover/focus and presentation choices.
    pub fn chart_reader_state(&self, base: &ReaderState) -> ReaderState {
        ReaderState {
            coordinate: self.coordinate.or(base.coordinate),
            mark: self.mark.or(base.mark),
            stack: self.stack.or(base.stack),
            fill: self.fill.or(base.fill),
            stroke: self.stroke.or(base.stroke),
            selection: self.selection.clone(),
            hover: self.hover.clone(),
            focus: self.focus.clone(),
            brush: self.brush.or(base.brush),
            hidden_series: if self.hidden_series.is_empty() {
                base.hidden_series.clone()
            } else {
                self.hidden_series.clone()
            },
            overrides: base.overrides.clone(),
            zoom: self.zoom.clone().or_else(|| base.zoom.clone()),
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
                if let Err(error) = scheme.validate() {
                    return Err(WorkspaceError::InvalidColorScheme(error.to_string()));
                }
                if next.color_scheme != scheme {
                    next.color_scheme = scheme;
                    effects.push(WorkspaceEffect::ColorSchemeChanged);
                }
            }
            WorkspaceAction::SetColorOverride { category, color } => {
                let mut scheme = next.color_scheme.clone();
                match color {
                    Some(color) => scheme.set_category_override(category, color),
                    None => {
                        scheme.clear_category_override(&category);
                    }
                }
                if scheme != next.color_scheme {
                    next.color_scheme = scheme;
                    effects.push(WorkspaceEffect::ColorSchemeChanged);
                }
            }
            WorkspaceAction::SetColorParams { lightness, chroma } => {
                let mut scheme = next.color_scheme.clone();
                if let Some(lightness) = lightness {
                    scheme.lightness = lightness;
                }
                if let Some(chroma) = chroma {
                    scheme.chroma = chroma;
                }
                if let Err(error) = scheme.validate() {
                    return Err(WorkspaceError::InvalidColorScheme(error.to_string()));
                }
                if scheme != next.color_scheme {
                    next.color_scheme = scheme;
                    effects.push(WorkspaceEffect::ColorSchemeChanged);
                }
            }
            WorkspaceAction::SetCoordinate { coordinate } => {
                if next.coordinate != coordinate {
                    next.coordinate = coordinate;
                    effects.push(WorkspaceEffect::PresentationChanged);
                }
            }
            WorkspaceAction::SetMark { mark } => {
                if next.mark != mark {
                    next.mark = mark;
                    effects.push(WorkspaceEffect::PresentationChanged);
                }
            }
            WorkspaceAction::SetStack { stack } => {
                if next.stack != stack {
                    next.stack = stack;
                    effects.push(WorkspaceEffect::PresentationChanged);
                }
            }
            WorkspaceAction::SetFill { fill } => {
                if next.fill != fill {
                    next.fill = fill;
                    effects.push(WorkspaceEffect::PresentationChanged);
                }
            }
            WorkspaceAction::SetStroke { stroke } => {
                if next.stroke != stroke {
                    next.stroke = stroke;
                    effects.push(WorkspaceEffect::PresentationChanged);
                }
            }
            WorkspaceAction::SetBrush { brush } => {
                if next.brush != brush {
                    next.brush = brush;
                    effects.push(WorkspaceEffect::BrushChanged);
                }
            }
            WorkspaceAction::SetZoom { zoom } => {
                if next.zoom != zoom {
                    next.zoom = zoom;
                    effects.push(WorkspaceEffect::PresentationChanged);
                }
            }
            WorkspaceAction::ToggleSeries { series } => {
                let hidden = if let Some(index) = next
                    .hidden_series
                    .iter()
                    .position(|existing| existing == &series)
                {
                    next.hidden_series.remove(index);
                    false
                } else {
                    next.hidden_series.push(series.clone());
                    true
                };
                effects.push(WorkspaceEffect::LegendToggled { series, hidden });
            }
            WorkspaceAction::ApplyDelta { delta } => {
                if let Err(errors) = next.data.apply_delta(&delta) {
                    return Err(WorkspaceError::DeltaRejected(format!(
                        "{:?}",
                        errors.as_slice()
                    )));
                }
                if next.prune_missing_ids() {
                    effects.push(WorkspaceEffect::SelectionChanged);
                }
                effects.push(WorkspaceEffect::DataChanged);
            }
            WorkspaceAction::SetData { data } => {
                if next.data != data {
                    next.data = data;
                    if next.prune_missing_ids() {
                        effects.push(WorkspaceEffect::SelectionChanged);
                    }
                    effects.push(WorkspaceEffect::DataChanged);
                }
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
            WorkspaceAction::SetTablePageScope { enabled } => {
                if next.table_page_scope != enabled {
                    next.table_page_scope = enabled;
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
    SetTablePageScope {
        enabled: bool,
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
    /// Replace the whole shared dataset (for example after a backend refresh).
    SetData {
        data: Data,
    },
    /// Reader presentation choices shared by chart and controls.
    SetColorOverride {
        category: String,
        color: Option<Color>,
    },
    SetColorParams {
        lightness: Option<f64>,
        chroma: Option<f64>,
    },
    SetCoordinate {
        coordinate: Option<Coordinate>,
    },
    SetMark {
        mark: Option<Mark>,
    },
    SetStack {
        stack: Option<StackMode>,
    },
    SetFill {
        fill: Option<bool>,
    },
    SetStroke {
        stroke: Option<bool>,
    },
    SetBrush {
        brush: Option<Brush>,
    },
    SetZoom {
        zoom: Option<AxisZoom>,
    },
    ToggleSeries {
        series: String,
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
    PresentationChanged,
    BrushChanged,
    LegendToggled { series: String, hidden: bool },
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
    InvalidColorScheme(String),
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RowNotFound(id) => write!(f, "row {id:?} was not found"),
            Self::RowFieldsNotMap(id) => write!(f, "row {id:?} fields are not a map"),
            Self::DeltaRejected(message) => write!(f, "data delta rejected: {message}"),
            Self::InvalidColorScheme(message) => write!(f, "invalid colour scheme: {message}"),
        }
    }
}

impl std::error::Error for WorkspaceError {}
