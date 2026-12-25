//! Accessible data table readout (ADR 0042).
//!
//! The engine has no prose titles or locale strings; this module derives a deterministic table
//! of the visible rows plus a short structural summary so screen readers, hosts and LLM
//! consumers can read the data a figure draws without pixels.

use crate::scene::Scene;
use crate::spec::{Coordinate, Mark};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A screen-reader-oriented table of the scene's visible rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessibleTable {
    /// Column names in display order: `id`, declared series field, then remaining fields sorted.
    pub columns: Vec<String>,
    /// Row values aligned to `columns` (`id` is the row id, other values use `Datum::label()`).
    pub rows: Vec<Vec<String>>,
    /// Visible row ids in scene order.
    pub row_ids: Vec<String>,
    /// Effective selected row ids (pruned to visible rows, in reader selection order).
    #[serde(default)]
    pub selected_row_ids: Vec<String>,
    /// Effective hovered row id, if any.
    #[serde(default)]
    pub hovered_row_id: Option<String>,
    /// Effective keyboard-focused row id, if any.
    #[serde(default)]
    pub focused_row_id: Option<String>,
    /// Series labels currently hidden by the reader, in legend order.
    #[serde(default)]
    pub hidden_series: Vec<String>,
    /// One-line deterministic structural summary (mark, coordinate, row counts, channels, series).
    pub summary: String,
}

fn mark_name(mark: Mark) -> &'static str {
    match mark {
        Mark::Bar => "bar",
        Mark::Line => "line",
        Mark::Area => "area",
        Mark::Point => "point",
        Mark::Rect => "rect",
        Mark::Rule => "rule",
        Mark::Text => "text",
    }
}

fn coordinate_name(coordinate: Coordinate) -> &'static str {
    match coordinate {
        Coordinate::Cartesian => "cartesian",
        Coordinate::Theta => "theta",
        Coordinate::Polar => "polar",
    }
}

impl AccessibleTable {
    /// Render the table as RFC 4180-style CSV with a header row, `\n` line endings (including
    /// a trailing newline) and minimal quoting for fields containing comma, quote, CR or LF.
    pub fn to_csv(&self) -> String {
        let mut out = String::new();
        write_csv_row(&mut out, &self.columns);
        for row in &self.rows {
            write_csv_row(&mut out, row);
        }
        out
    }
}

fn write_csv_row(out: &mut String, cells: &[String]) {
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        if cell.contains(',') || cell.contains('"') || cell.contains('\n') || cell.contains('\r') {
            out.push('"');
            for ch in cell.chars() {
                if ch == '"' {
                    out.push('"');
                }
                out.push(ch);
            }
            out.push('"');
        } else {
            out.push_str(cell);
        }
    }
    out.push('\n');
}

impl AccessibleTable {
    /// Render the table as a Markdown table with a header row, pipe escaping and `\n` line
    /// endings (M85, ADR 0091).
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        write_markdown_row(&mut out, &self.columns);
        out.push('|');
        for _ in &self.columns {
            out.push_str(" --- |");
        }
        out.push('\n');
        for row in &self.rows {
            write_markdown_row(&mut out, row);
        }
        out
    }

    /// Render the table as an HTML `<table>` with `thead`/`tbody`, escaping cell text
    /// (`&`, `<`, `>`, `"`, `'`) and turning CR/LF into `<br>` (ADR 0103).
    pub fn to_html(&self) -> String {
        let mut out = String::from("<table>\n<thead>\n<tr>");
        for column in &self.columns {
            out.push_str("<th>");
            out.push_str(&html_cell(column));
            out.push_str("</th>");
        }
        out.push_str("</tr>\n</thead>\n<tbody>\n");
        for row in &self.rows {
            out.push_str("<tr>");
            for cell in row {
                out.push_str("<td>");
                out.push_str(&html_cell(cell));
                out.push_str("</td>");
            }
            out.push_str("</tr>\n");
        }
        out.push_str("</tbody>\n</table>\n");
        out
    }
}

fn html_cell(cell: &str) -> String {
    cell.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
        .replace("\r\n", "<br>")
        .replace(['\r', '\n'], "<br>")
}

fn markdown_cell(cell: &str) -> String {
    cell.replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace("\r\n", "<br>")
        .replace(['\r', '\n'], "<br>")
}

fn write_markdown_row(out: &mut String, cells: &[String]) {
    out.push('|');
    for cell in cells {
        out.push(' ');
        out.push_str(&markdown_cell(cell));
        out.push_str(" |");
    }
    out.push('\n');
}

impl Scene {
    /// Render the accessible table readout of the current scene as CSV (see
    /// [`AccessibleTable::to_csv`]).
    pub fn to_csv(&self) -> String {
        self.accessible_table().to_csv()
    }

    /// Render the accessible table readout of the current scene as Markdown (see
    /// [`AccessibleTable::to_markdown`]).
    pub fn to_markdown(&self) -> String {
        self.accessible_table().to_markdown()
    }

    /// Render the accessible table readout of the current scene as HTML (see
    /// [`AccessibleTable::to_html`]).
    pub fn to_html(&self) -> String {
        self.accessible_table().to_html()
    }

    /// Derive the accessible table readout for the current scene.
    pub fn accessible_table(&self) -> AccessibleTable {
        let mut fields: BTreeSet<String> = BTreeSet::new();
        for row in &self.rows {
            fields.extend(row.fields.keys().cloned());
        }
        let mut columns = vec!["id".to_string()];
        if let Some(series_field) = &self.series_field
            && series_field != "id"
        {
            columns.push(series_field.clone());
        }
        for field in fields {
            if field != "id" && Some(&field) != self.series_field.as_ref() {
                columns.push(field);
            }
        }
        let rows: Vec<Vec<String>> = self
            .rows
            .iter()
            .map(|row| {
                columns
                    .iter()
                    .map(|column| {
                        if column == "id" {
                            row.id.clone()
                        } else {
                            row.fields
                                .get(column)
                                .map(|datum| datum.label())
                                .unwrap_or_default()
                        }
                    })
                    .collect()
            })
            .collect();
        let row_ids: Vec<String> = self.rows.iter().map(|row| row.id.clone()).collect();
        let mut summary = format!(
            "{} chart in {} coordinates: {} rows",
            mark_name(self.controls.mark),
            coordinate_name(self.coordinate),
            self.rows.len()
        );
        if self.readout.rows_hidden > 0 {
            summary.push_str(&format!(" ({} hidden)", self.readout.rows_hidden));
        }
        if !self.controls.legend.is_empty() {
            let series: Vec<&str> = self
                .controls
                .legend
                .iter()
                .map(|entry| entry.series.as_str())
                .collect();
            summary.push_str(&format!("; series: {}", series.join(", ")));
        }
        let mut channels = Vec::new();
        for (name, channel) in self.encoding.channels() {
            if let Some(channel) = channel {
                channels.push(format!("{name}={}", channel.field));
            }
        }
        if !channels.is_empty() {
            summary.push_str(&format!("; {}", channels.join(", ")));
        }
        let selected_row_ids = self.controls.selection.clone();
        let hovered_row_id = self.controls.hover.clone();
        let focused_row_id = self.controls.focus.clone();
        let hidden_series: Vec<String> = self
            .controls
            .legend
            .iter()
            .filter(|entry| entry.hidden)
            .map(|entry| entry.series.clone())
            .collect();
        AccessibleTable {
            columns,
            rows,
            row_ids,
            selected_row_ids,
            hovered_row_id,
            focused_row_id,
            hidden_series,
            summary,
        }
    }
}
