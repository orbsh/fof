//! FoF — Form of Figures.
//!
//! A closed, typed visualization grammar. The model is a value (ADR 0002): a [`Spec`] carries
//! the data, the mark, the encoding and the transforms; the engine computes a figure from it.
//!
//! M1: typed spec, validation diagnostics with paths, JSON Schema export behind the `schema`
//! feature. M2: data evaluation, scales and ticks, axes and labels, mark geometry, the scene
//! graph (with scale/axis/mark readouts), the SVG backend, and the PNG backend behind the `png`
//! feature. M3: row deltas by id, reader state with presentation declarations, the canonical
//! build from (spec, data, state), exported controls and bar stacking. M4: interaction
//! declarations, hit testing, data↔pixel mapping, selection/hover/brush events and exported
//! interaction controls. M5 adds the browser carrier in `fof-wasm` (wasm + canvas 2D Addon
//! module). M6: acc binary and JSON text carriers, theta/polar coordinates, smooth/dodge/stack
//! polish, and small-multiples composition (ADR 0012). M7: log scales, continuous colour,
//! shape channel, and per-series mark overrides (ADR 0013). M8: cartesian grid, polar axis/grid
//! chrome and theta donut hole (ADR 0014). M9: rect/rule/text marks and the text channel (ADR 0015).
//! M10: time scales (ADR 0016). M11: sequential palette token and polar label collision (ADR 0017).
//! M12: row-driven transitions (ADR 0018). M13: cross-chart linkage through a local slot (ADR 0019).
//! M14: entering/exiting rows in transitions (ADR 0020). M15: wasm linkage binding (ADR 0021).
//! M16: wasm transition binding (ADR 0022). M17: multi-field linkage tuples (ADR 0023).
//! M18: JS transition timer wrapper (ADR 0024). M19: persistent linkage slot text (ADR 0025).
//! M20: per-field transition enter/exit baselines (ADR 0026). M21: transition from a
//! `DataDelta` (ADR 0027). M22: time-string interpolation (ADR 0028). M23: acc direct JSON
//! bridge (ADR 0029). M24: inferred transition baselines (ADR 0030). M25: geometry path
//! morphing (ADR 0031). M26: cross-mark scene morphing (ADR 0032). M27: `MorphTransition`
//! cross-spec transition wrapper (ADR 0033). M28: fluxen container wasm build step (ADR 0034).
//! M29: wasm/JS binding for `MorphTransition` (ADR 0035). M30: JS timer wrapper timeout and
//! force-finish (ADR 0036). M31: in-progress brush drag preview (ADR 0037). M32: tooltip
//! declaration and layout (ADR 0038). M33: axis and legend hit testing (ADR 0039). M34:
//! keyboard navigation and accessible row focus (ADR 0040). M35: scene snapshot JSON export
//! (ADR 0041). M36: accessible table readout (ADR 0042). M37: bin data transform (ADR 0043).
//! M38: fold data transform (ADR 0044). M39: window data transform (ADR 0045). M40: legend
//! click toggle (ADR 0046). M41: wasm SVG export (ADR 0047). M42: focus highlight painting
//! (ADR 0048). M43: cumsum data transform (ADR 0049). M44: wasm schema export (ADR 0050). M45:
//! wasm PNG export (ADR 0051). M46: wasm validation export (ADR 0052). M47: normalize data
//! transform (ADR 0053). M48: diff data transform (ADR 0054). M49: accessible table interaction
//! state (ADR 0055). M50: static legend painting (ADR 0056). M51: limit data transform (ADR
//! 0057). M52: rank data transform (ADR 0058). M53: scaled PNG export (ADR 0059). M54: median
//! aggregate/window op (ADR 0060). M55: lag data transform (ADR 0061). M56: first/last
//! aggregate and window ops (ADR 0062). M57: variance/std_dev aggregate and window ops (ADR
//! 0063). M58: count_distinct aggregate and window op (ADR 0064). M59: wasm mark hit testing
//! exports (ADR 0065). M60: continuous-scale pixel/value mapping and wasm exports (ADR 0066).
//! M61: discrete-scale category mapping and wasm exports (ADR 0067). M62: rename data transform
//! (ADR 0068). M63: window alignment (ADR 0069). M64: mode aggregate and window op (ADR 0070).
//! M65: select data transform (ADR 0071). M66: wasm effective state export (ADR 0072). M67:
//! drop data transform (ADR 0073). M68: wrapped horizontal legend layout (ADR 0074). M69: clamp
//! data transform (ADR 0075). M70: dedupe data transform (ADR 0076). M71: static exports with
//! wrapped legend layout (ADR 0077). M72: limit row offset (ADR 0078). M73: fill data transform
//! (ADR 0079). M74: accessible table CSV export (ADR 0080). M75: drop_null data transform
//! (ADR 0081). M76: reverse data transform (ADR 0082). M77: range aggregate and window op
//! (ADR 0083). M78: null filter predicates (ADR 0084). M79: sample data transform (ADR 0085).
//! M80: product aggregate and window op (ADR 0086). M81: running extrema transforms (ADR 0087).
//! M82: running product transform (ADR 0088). M83: window group_by partitions (ADR 0089).
//! M84: cumulative group_by partitions (ADR 0090). M85: accessible table Markdown export
//! (ADR 0091). M86: diff/lag group_by partitions (ADR 0092). M87: in filter predicate
//! (ADR 0093). M88: like wildcard filter predicate (ADR 0094). M89: smooth group_by partitions
//! (ADR 0095). M90: between numeric range filter predicate (ADR 0096). M91: fluxen Addon
//! integration (ADR 0097). M92: round numeric transform (ADR 0098). M93: ewma transform
//! (ADR 0099). M94: zscore transform and shared group_by duplicate validation (ADR 0100). M95:
//! like predicate ignore_case option (ADR 0101). M96: percent group-share transform
//! (ADR 0102). M97: HTML accessible-table export (ADR 0103). M98: top_n per-partition row
//! selection transform (ADR 0104). M99: log transform (ADR 0105). M100: exp transform
//! (ADR 0106). M101: reentrant-safe wasm event dispatch and browser overlay hooks (ADR 0107).
//! M102: continuous colour legend data and wasm export (ADR 0108). M103: quantile aggregate/window
//! op (ADR 0109).
//!
//! ## v2 grammar
//!
//! The `v2` line removes `theta` and `area`: coordinates are `cartesian`/`polar`; `area` is
//! `line.fill`. It adds the `sqrt` scale, `line.smooth`/`line.closed`, weighted category bands and
//! `axis_layout.unit_extent` (pie B), the OKLCH [`ColorScheme`] wired into [`Style`], monotone
//! curve smoothing, `TableModel`/`WorkspaceState` linked table views, and overlay/tooltip guide
//! primitives (ADR 0110). ADR 0111 removed `rect`/`rule` from the 2D mark vocabulary (heatmaps
//! are 3D data marks, thresholds are annotations). ADR 0112 makes acc the default carrier with
//! schema-bearing `TypedRecords` data and makes JSON data columnar (with `DataDelta` using the
//! same columnar row sets and optional `missing` metadata).

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unwrap_in_result,
        clippy::panic_in_result_fn
    )
)]

mod access;
mod anim;
mod axis;
mod carrier;
mod chrome;
mod color;
mod compose;
mod controls;
mod curve;
mod data;
#[cfg(feature = "acc-carrier")]
mod data_acc;
mod data_serde;
mod interact;
mod link;
mod overlay;
mod scale;
mod scene;
mod spec;
mod state;
mod svg;
mod table;
mod tooltip;
mod validate;
mod workspace;

pub use access::AccessibleTable;
pub use anim::{Easing, MorphTransition, Transition, TransitionBaselines, TransitionTiming};
pub use axis::{
    AxisError, CategoryLayout, CategorySlot, CategorySpacing, ContinuousAxis, ScaleTransform,
};
pub use carrier::CarrierError;
pub use chrome::{AxisHit, AxisPart, LegendHit, LegendItemLayout, LegendOrientation};
pub use color::{
    ColorScheme, ColorSchemeError, DataColorConfig, HighlightConfig, HighlightKind, HueRange,
    LcDelta, Oklch, RoleOverride,
};
pub use compose::{Composition, GridLayout, Panel, small_multiples};
pub use controls::{
    CategoryColorControl, ChartControls, ControlOption, LegendControl, SelectControl,
    SliderControl, TableColumnControl, TableControls,
};
pub use curve::{CurveError, catmull_rom_smooth, monotone_smooth};
pub use data::{DataRow, Datum};
pub use interact::{
    Event, EventRow, HIT_TOLERANCE, Hit, Key, PointerEvent, axis_at_pixel, events, key_event,
    reset_axis_zoom, toggle_legend, toggle_legend_wrapped, zoom_axis_at_pixel,
};
pub use link::{LinkSlot, link_slot_from_selection, linked_rows, state_with_link};
pub use overlay::{
    MarkOverlayProvider, OverlayEvent, OverlayKind, OverlayPlacement, OverlayProvider,
    OverlayRegistry, OverlaySlot, mark_overlay_slots,
};
pub use scale::{
    BAND_OCCUPANCY, BandScale, LinearScale, LogScale, PointScale, SqrtScale, TARGET_TICKS,
    TimeScale, linear_ticks, parse_time_str, time_ms,
};
pub use scene::{
    AxisInfo, AxisTick, Color, ColorLegend, ColorLegendStop, ColorLegendTick, Controls, Domain,
    Element, Geometry, LegendEntry, Margin, MarkGeometry, PolarAxes, PolarTick, Readout, ScaleInfo,
    Scene, SceneError, Shape, ShapeEntry, Style, TextAnchor, TickInfo, View, build_scene,
    build_scene_with,
};
pub use spec::{
    AggregateKind, AggregateOp, AxisLayout, CategoryInterval, Channel, CompareOp, Coordinate, Data,
    DataDelta, Encoding, Interaction, LayoutAxis, LineStyle, Mark, Predicate, Presentation, Row,
    ScaleType, SelectMode, Series, SortKey, SortOrder, Spec, StackMode, Tooltip, Transform, Value,
    WindowAlign,
};
pub use state::{AxisRange, AxisZoom, Brush, ReaderState, SeriesOverride};
pub use svg::{to_svg, to_svg_with_legend, to_svg_with_legend_wrapped};
pub use table::{
    DatasetDelta, RowPage, TableModel, TableQuery, TableRow, TableSource, TableViewState,
    build_table_model, first_appearance_columns, table_model_from_page,
};
pub use tooltip::{
    GuidePoint, GuideShape, TooltipComparison, TooltipEntry, TooltipGuide, TooltipLayout,
    TooltipSide, tooltip_layout,
};
pub use validate::{Code, Diagnostic, Path, PathSegment, ValidationErrors, validate};
pub use workspace::{
    ChartView, SelectionMode, WorkspaceAction, WorkspaceEffect, WorkspaceError, WorkspaceState,
    WorkspaceUpdate,
};

#[cfg(feature = "png")]
pub use png::{
    PngError, to_png, to_png_scaled, to_png_with_legend, to_png_with_legend_scaled,
    to_png_with_legend_wrapped, to_png_with_legend_wrapped_scaled,
};

#[cfg(feature = "png")]
mod png;

#[cfg(feature = "acc-carrier")]
pub use carrier::{
    acc_json_spec, acc_json_spec_from_descriptor, acc_json_state_spec, decode_color, decode_data,
    decode_delta, decode_spec, decode_state, encode_color, encode_data, encode_delta, encode_spec,
    encode_state,
};

#[cfg(feature = "json")]
pub use carrier::{
    color_from_json, color_to_json, data_from_json, data_to_json, delta_from_json, delta_to_json,
    link_slot_from_json, link_slot_to_json, margin_from_json, margin_to_json, scene_to_json,
    spec_from_json, spec_to_json, state_from_json, state_to_json, style_from_json, style_to_json,
};

#[cfg(feature = "schema")]
pub use schema::{spec_schema, state_schema};

#[cfg(feature = "schema")]
mod schema;
