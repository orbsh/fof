//! Tooltip content layout (ADR 0038).
//!
//! The engine does not create a tooltip unless the spec declares
//! `interaction.tooltip`; this module turns that declaration plus a row and an anchor point
//! into a deterministic box (content entries + clamped placement).

use crate::scene::{Scene, Style};

/// Placement side chosen for the tooltip box relative to its anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TooltipSide {
    Right,
    Left,
}

/// One tooltip field line: declaration field name plus formatted row value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooltipEntry {
    pub field: String,
    pub value: String,
}

/// Deterministic tooltip box layout in view pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct TooltipLayout {
    /// Title entry (field name + value) when the tooltip declares `title`.
    pub title: Option<TooltipEntry>,
    /// Entries in declared `fields` order.
    pub entries: Vec<TooltipEntry>,
    /// Pointer/view anchor the box was laid out around.
    pub anchor: (f64, f64),
    /// Box top-left position after placement and clamping to the scene bounds.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Preferred horizontal side chosen before clamping.
    pub side: TooltipSide,
    /// Row identity the tooltip was resolved for.
    pub row_id: String,
    /// Full row data (all row fields in sorted field order) so hosts can render rich overlays
    /// (for example images or links) without another lookup.
    pub row_fields: Vec<TooltipEntry>,
    /// Horizontal guide line pixel (the row's y value position), if the y channel is numeric.
    pub guide_y: Option<f64>,
    /// Vertical guide line pixel (the row's x value position), if the x channel is numeric.
    pub guide_x: Option<f64>,
}

const OFFSET: f64 = 12.0;
const PADDING: f64 = 8.0;
const LINE_HEIGHT_FACTOR: f64 = 1.4;
const CHAR_WIDTH_FACTOR: f64 = 0.6;

/// Lay out the declared tooltip for `row_id` around `anchor` (view pixels). Returns `None` when
/// no tooltip is declared or the row is not visible in the scene.
///
/// Box metrics are fixed from the style font size: padding 8, line height `font_size * 1.4`,
/// character width `font_size * 0.6`; entries measure `"field: value"` (title measures its
/// value). Placement prefers right/below at offset 12, flips left or above when it fits, and
/// clamps the top-left into the scene bounds.
pub fn tooltip_layout(
    scene: &Scene,
    style: &Style,
    row_id: &str,
    anchor: (f64, f64),
) -> Option<TooltipLayout> {
    let tooltip = scene.controls.interaction.tooltip.as_ref()?;
    let row = scene.row(row_id)?;
    let title = tooltip.title.as_ref().and_then(|field| {
        row.fields.get(field).map(|datum| TooltipEntry {
            field: field.clone(),
            value: datum.label(),
        })
    });
    let entries: Vec<TooltipEntry> = tooltip
        .fields
        .iter()
        .filter_map(|field| {
            row.fields.get(field).map(|datum| TooltipEntry {
                field: field.clone(),
                value: datum.label(),
            })
        })
        .collect();
    let row_fields = row
        .fields
        .iter()
        .map(|(field, datum)| TooltipEntry {
            field: field.clone(),
            value: datum.label(),
        })
        .collect();
    let font_size = if style.font_size.is_finite() && style.font_size > 0.0 {
        style.font_size
    } else {
        12.0
    };
    let mut max_chars = title
        .as_ref()
        .map(|entry| entry.value.chars().count())
        .unwrap_or(0);
    for entry in &entries {
        let width = entry.field.chars().count() + 2 + entry.value.chars().count();
        max_chars = max_chars.max(width);
    }
    let line_count = usize::from(title.is_some()) + entries.len();
    let width = max_chars as f64 * CHAR_WIDTH_FACTOR * font_size + 2.0 * PADDING;
    let height = line_count as f64 * LINE_HEIGHT_FACTOR * font_size + 2.0 * PADDING;
    let max_x = (scene.width - width).max(0.0);
    let max_y = (scene.height - height).max(0.0);
    let mut side = TooltipSide::Right;
    let mut x = anchor.0 + OFFSET;
    if x + width > scene.width {
        let left = anchor.0 - OFFSET - width;
        if left >= 0.0 {
            side = TooltipSide::Left;
            x = left;
        }
    }
    let mut y = anchor.1 + OFFSET;
    if y + height > scene.height {
        let above = anchor.1 - OFFSET - height;
        if above >= 0.0 {
            y = above;
        }
    }
    let cartesian = scene.coordinate == crate::spec::Coordinate::Cartesian;
    let guide_y = cartesian
        .then(|| {
            row.fields
                .get(&scene.encoding.y.field)
                .and_then(|datum| datum.as_number())
                .and_then(|value| scene.pixel_at_value("y", value))
        })
        .flatten();
    let guide_x = cartesian
        .then(|| {
            row.fields
                .get(&scene.encoding.x.field)
                .and_then(|datum| datum.as_number())
                .and_then(|value| scene.pixel_at_value("x", value))
        })
        .flatten();
    Some(TooltipLayout {
        title,
        entries,
        anchor,
        x: x.clamp(0.0, max_x),
        y: y.clamp(0.0, max_y),
        width,
        height,
        side,
        row_id: row_id.to_string(),
        row_fields,
        guide_y,
        guide_x,
    })
}
