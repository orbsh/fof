//! v2 table view model (PLAN-v2.md §4): a table is a projection/page/sort/filter view over the
//! same dataset as a chart. It never owns data of its own.

use std::cmp::Ordering;

use crate::data::{DataRow, Datum, eval_predicate, rows_from_data};
use crate::spec::{Data, DataDelta, Predicate, Row, SortKey, SortOrder};
use serde::{Deserialize, Serialize};

/// Local table view state. Shared filter/selection live on the workspace; sorting, column
/// projection and paging are table-local by default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableViewState {
    /// Column projection; empty means all fields in first-appearance order.
    pub columns: Vec<String>,
    /// Table-local sort keys; table sort does not reorder the chart's data path.
    pub sort: Vec<SortKey>,
    /// Zero-based page index.
    pub page: usize,
    /// Rows per page; `0` means one page containing all filtered rows.
    pub page_size: usize,
    /// Table-only filter (the shared filter also applies).
    pub local_filter: Option<Predicate>,
}

impl Default for TableViewState {
    fn default() -> Self {
        Self {
            columns: Vec::new(),
            sort: Vec::new(),
            page: 0,
            page_size: 20,
            local_filter: None,
        }
    }
}

/// Query parameters a host/backend adapter can send to a remote table source. It mirrors the
/// merged shared/local filter, sort, projection and paging of one workspace view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableQuery {
    pub shared_filter: Option<Predicate>,
    pub local_filter: Option<Predicate>,
    pub sort: Vec<SortKey>,
    pub columns: Vec<String>,
    pub page: usize,
    pub page_size: usize,
}

/// Alias matching the plan vocabulary for [`DataDelta`] row updates.
pub type DatasetDelta = DataDelta;

/// One backend page of rows returned for a [`TableQuery`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RowPage {
    pub rows: Vec<Row>,
    pub total_rows: usize,
    pub page: usize,
    pub page_size: usize,
    /// Opaque backend revision token for async invalidation.
    pub revision: Option<String>,
}

/// Server-side table adapter seam: a host or backend implements this to answer
/// [`TableQuery`] pages without moving HTTP into FoF core.
pub trait TableSource {
    type Error: std::error::Error + Send + Sync + 'static;

    fn fetch_page(&self, query: &TableQuery) -> Result<RowPage, Self::Error>;
}

/// The default in-memory `Data` implements the same table-source seam as remote backends,
/// applying shared/local filters, sorting and paging with the local table model semantics.
impl TableSource for Data {
    type Error = std::convert::Infallible;

    fn fetch_page(&self, query: &TableQuery) -> Result<RowPage, Self::Error> {
        let mut rows = rows_from_data(self);
        rows.retain(|row| {
            query
                .shared_filter
                .as_ref()
                .is_none_or(|predicate| eval_predicate(predicate, row))
                && query
                    .local_filter
                    .as_ref()
                    .is_none_or(|predicate| eval_predicate(predicate, row))
        });
        apply_sort(&mut rows, &query.sort);
        let total_rows = rows.len();
        let total_pages = if query.page_size == 0 {
            1
        } else {
            total_rows.div_ceil(query.page_size).max(1)
        };
        let page = query.page.min(total_pages.saturating_sub(1));
        let (start, end) = if query.page_size == 0 {
            (0, total_rows)
        } else {
            let start = page.saturating_mul(query.page_size);
            (
                start.min(total_rows),
                (start + query.page_size).min(total_rows),
            )
        };
        let by_id: std::collections::HashMap<&str, &Row> =
            self.rows.iter().map(|row| (row.id.as_str(), row)).collect();
        let rows = rows[start..end]
            .iter()
            .filter_map(|row| by_id.get(row.id.as_str()).map(|row| (*row).clone()))
            .collect();
        Ok(RowPage {
            rows,
            total_rows,
            page,
            page_size: query.page_size,
            revision: None,
        })
    }
}

impl TableViewState {
    /// Build the backend-facing query for this table view plus the workspace shared filter.
    pub fn query(&self, shared_filter: Option<Predicate>) -> TableQuery {
        TableQuery {
            shared_filter,
            local_filter: self.local_filter.clone(),
            sort: self.sort.clone(),
            columns: self.columns.clone(),
            page: self.page,
            page_size: self.page_size,
        }
    }
}

/// One row in the rendered table page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableRow {
    pub id: String,
    /// Cells aligned with `TableModel.columns`.
    pub cells: Vec<Datum>,
    pub selected: bool,
    pub hovered: bool,
    pub focused: bool,
}

/// The computed table model for one view state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableModel {
    pub columns: Vec<String>,
    /// Active table-local sort keys, so hosts can render header indicators without reading
    /// the separate view state.
    pub sort: Vec<SortKey>,
    pub rows: Vec<TableRow>,
    pub total_rows: usize,
    pub page: usize,
    pub page_size: usize,
    pub total_pages: usize,
    /// Backend revision token when this model came from a remote [`TableSource`] page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

/// Build the table model from source data, the shared filter and the table's own view state.
pub fn build_table_model(
    data: &Data,
    shared_filter: Option<&Predicate>,
    view: &TableViewState,
    selection: &[String],
    hover: Option<&str>,
    focus: Option<&str>,
) -> TableModel {
    let columns = if view.columns.is_empty() {
        first_appearance_columns(data)
    } else {
        view.columns.clone()
    };
    let mut rows: Vec<DataRow> = rows_from_data(data);
    rows.retain(|row| {
        shared_filter.is_none_or(|predicate| eval_predicate(predicate, row))
            && view
                .local_filter
                .as_ref()
                .is_none_or(|predicate| eval_predicate(predicate, row))
    });
    apply_sort(&mut rows, &view.sort);
    let total_rows = rows.len();
    let total_pages = if view.page_size == 0 {
        1
    } else {
        total_rows.div_ceil(view.page_size).max(1)
    };
    let page = view.page.min(total_pages.saturating_sub(1));
    let (start, end) = if view.page_size == 0 {
        (0, total_rows)
    } else {
        let start = page.saturating_mul(view.page_size);
        (
            start.min(total_rows),
            (start + view.page_size).min(total_rows),
        )
    };
    let page_rows = rows
        .get(start..end)
        .unwrap_or(&[])
        .iter()
        .map(|row| TableRow {
            id: row.id.clone(),
            cells: columns
                .iter()
                .map(|column| row.get(column).cloned().unwrap_or(Datum::Null))
                .collect(),
            selected: selection.iter().any(|id| id == &row.id),
            hovered: hover == Some(row.id.as_str()),
            focused: focus == Some(row.id.as_str()),
        })
        .collect();
    TableModel {
        columns,
        sort: view.sort.clone(),
        rows: page_rows,
        total_rows,
        page,
        page_size: view.page_size,
        total_pages,
        revision: None,
    }
}

/// Build the rendered table model from one backend [`RowPage`] using the same projection,
/// selection/hover/focus flags and revision metadata as the local model. Useful for remote
/// `TableSource` adapters that return pages instead of keeping a local `Data`.
pub fn table_model_from_page(
    page: RowPage,
    view: &TableViewState,
    selection: &[String],
    hover: Option<&str>,
    focus: Option<&str>,
) -> TableModel {
    let columns = if view.columns.is_empty() {
        let mut columns = Vec::new();
        for row in &page.rows {
            if let crate::spec::Value::Map(pairs) = &row.fields {
                for (key, _) in pairs {
                    if !columns.iter().any(|existing| existing == key) {
                        columns.push(key.clone());
                    }
                }
            }
        }
        columns
    } else {
        view.columns.clone()
    };
    let total_pages = if page.page_size == 0 {
        1
    } else {
        page.total_rows.div_ceil(page.page_size).max(1)
    };
    let rows = page
        .rows
        .iter()
        .map(|row| {
            let fields: std::collections::BTreeMap<String, Datum> =
                if let crate::spec::Value::Map(pairs) = &row.fields {
                    pairs
                        .iter()
                        .map(|(key, value)| (key.clone(), Datum::from_value(value)))
                        .collect()
                } else {
                    std::collections::BTreeMap::new()
                };
            TableRow {
                id: row.id.clone(),
                cells: columns
                    .iter()
                    .map(|column| fields.get(column).cloned().unwrap_or(Datum::Null))
                    .collect(),
                selected: selection.iter().any(|id| id == &row.id),
                hovered: hover == Some(row.id.as_str()),
                focused: focus == Some(row.id.as_str()),
            }
        })
        .collect();
    TableModel {
        columns,
        sort: view.sort.clone(),
        rows,
        total_rows: page.total_rows,
        page: page.page,
        page_size: page.page_size,
        total_pages,
        revision: page.revision,
    }
}

/// Column order: fields in first-appearance order across raw rows; row ids are not columns.
pub fn first_appearance_columns(data: &Data) -> Vec<String> {
    let mut columns = Vec::new();
    for row in &data.rows {
        if let crate::spec::Value::Map(pairs) = &row.fields {
            for (key, _) in pairs {
                if !columns.iter().any(|existing| existing == key) {
                    columns.push(key.clone());
                }
            }
        }
    }
    columns
}

/// Stable sort of rows by the table's sort keys. Empty sort keys leave the order unchanged.
pub fn apply_sort(rows: &mut [DataRow], keys: &[SortKey]) {
    if keys.is_empty() {
        return;
    }
    rows.sort_by(|left, right| {
        for key in keys {
            let left_value = left.get(&key.field).unwrap_or(&Datum::Null);
            let right_value = right.get(&key.field).unwrap_or(&Datum::Null);
            let ordering = left_value.cmp_total(right_value);
            let ordering = match key.order {
                SortOrder::Asc => ordering,
                SortOrder::Desc => ordering.reverse(),
            };
            if ordering != Ordering::Equal {
                return ordering;
            }
        }
        Ordering::Equal
    });
}
