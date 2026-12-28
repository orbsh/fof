//! FoF browser carrier: wasm-bindgen Addon module and canvas 2D backend (ADR 0011).
//!
//! The core crate stays host-free: this crate parses the plain JS values that cross the fluxen
//! Addon boundary (ADR 0081), builds the scene with `fof`, paints the scene's paint list on a
//! browser `CanvasRenderingContext2d`, and routes pointer events through `fof::events`.
//!
//! Addon contract:
//! `mount(el, data, host, options) -> ctx`, `apply(ctx, delta)`, `update(ctx, data)`,
//! `resize(ctx, w, h)`, `unmount(ctx)`.
//!
//! `data` (mount/update payload): `{ spec, data?, state? }`; `options` (mount-time):
//! `{ style, margin }`; `delta` (apply): any of `{ spec?, data?, row_delta?, state?, style? }`.
//! A `spec` delta without `data`/`row_delta` resets the table to the new spec's inline rows.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};

use fof::{
    AxisPart, Data, DataDelta, Datum, Easing, Event, EventRow, Key, LayoutAxis,
    LegendOrientation, LinkSlot, Margin, MorphTransition, PointerEvent, ReaderState, Scene,
    SceneError, Spec, Style, TableViewState, TooltipSide, Transition, TransitionBaselines,
    TransitionTiming, WorkspaceAction, WorkspaceState, axis_at_pixel, build_scene_with,
    build_table_model, events, key_event, link_slot_from_json, link_slot_from_selection,
    link_slot_to_json, linked_rows as fof_linked_rows, reset_axis_zoom, state_with_link,
    toggle_legend, toggle_legend_wrapped, tooltip_layout as fof_tooltip_layout,
    zoom_axis_at_pixel,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement, MouseEvent as WebMouseEvent,
    PointerEvent as WebPointerEvent, WheelEvent as WebWheelEvent,
};

thread_local! {
    static CONTEXTS: RefCell<HashMap<u32, Context>> = RefCell::new(HashMap::new());
    static NEXT_ID: Cell<u32> = const { Cell::new(1) };
}

#[derive(Clone)]
struct Document {
    spec: Spec,
    data: Data,
    state: ReaderState,
    style: Style,
    margin: Margin,
    width: f64,
    height: f64,
}

#[derive(Clone)]
enum ActiveTransition {
    Rows(Transition),
    Morph(MorphTransition),
}

struct Context {
    host: HtmlElement,
    canvas: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
    hooks: JsValue,
    doc: Document,
    scene: Scene,
    transition: Option<ActiveTransition>,
    drag_start: Option<(f64, f64)>,
    hover_axis: Option<LayoutAxis>,
    _listeners: Vec<Closure<dyn FnMut(WebPointerEvent)>>,
    _wheel_listeners: Vec<Closure<dyn FnMut(WebWheelEvent)>>,
    _dblclick_listeners: Vec<Closure<dyn FnMut(WebMouseEvent)>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MountPayload {
    spec: Spec,
    #[serde(default)]
    data: Option<Data>,
    #[serde(default)]
    state: ReaderState,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModuleOptions {
    style: Style,
    margin: Margin,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Delta {
    #[serde(default)]
    spec: Option<Spec>,
    #[serde(default)]
    data: Option<Data>,
    #[serde(default)]
    row_delta: Option<DataDelta>,
    #[serde(default)]
    state: Option<ReaderState>,
    #[serde(default)]
    style: Option<Style>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum TransitionEasing {
    Linear,
    EaseOutCubic,
    EaseInOutCubic,
}

impl From<TransitionEasing> for Easing {
    fn from(easing: TransitionEasing) -> Self {
        match easing {
            TransitionEasing::Linear => Easing::Linear,
            TransitionEasing::EaseOutCubic => Easing::EaseOutCubic,
            TransitionEasing::EaseInOutCubic => Easing::EaseInOutCubic,
        }
    }
}

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
struct BaselinesPayload {
    #[serde(default)]
    enter: BTreeMap<String, f64>,
    #[serde(default)]
    exit: BTreeMap<String, f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TransitionDeltaPayload {
    delta: DataDelta,
    duration_ms: f64,
    #[serde(default = "default_transition_easing")]
    easing: TransitionEasing,
    #[serde(default)]
    baselines: Option<BaselinesPayload>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TransitionPayload {
    spec: Spec,
    #[serde(default)]
    data: Option<Data>,
    #[serde(default)]
    state: Option<ReaderState>,
    duration_ms: f64,
    #[serde(default = "default_transition_easing")]
    easing: TransitionEasing,
    #[serde(default)]
    baselines: Option<BaselinesPayload>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MorphTransitionPayload {
    spec: Spec,
    #[serde(default)]
    data: Option<Data>,
    #[serde(default)]
    state: Option<ReaderState>,
    duration_ms: f64,
    #[serde(default = "default_transition_easing")]
    easing: TransitionEasing,
}

fn default_transition_easing() -> TransitionEasing {
    TransitionEasing::Linear
}

fn err(message: impl Into<String>) -> JsValue {
    JsValue::from_str(&message.into())
}

fn js_to_json(value: &JsValue, what: &str) -> Result<serde_json::Value, String> {
    let text = js_sys::JSON::stringify(value).map_err(|_| format!("{what}: not a JSON value"))?;
    let text = text
        .as_string()
        .ok_or_else(|| format!("{what}: not a JSON value"))?;
    serde_json::from_str(&text).map_err(|error| format!("{what}: {error}"))
}

fn from_js<T: DeserializeOwned>(value: &JsValue, what: &str) -> Result<T, String> {
    let json = js_to_json(value, what)?;
    serde_json::from_value(json).map_err(|error| format!("{what}: {error}"))
}

fn json_to_js(value: &serde_json::Value) -> JsValue {
    serde_json::to_string(value)
        .ok()
        .and_then(|text| js_sys::JSON::parse(&text).ok())
        .unwrap_or(JsValue::NULL)
}

fn view_of(doc: &Document) -> fof::View {
    fof::View {
        width: doc.width,
        height: doc.height,
        margin: doc.margin,
    }
}

fn scene_error_text(error: SceneError) -> String {
    match error {
        SceneError::Invalid(errors) => format!("invalid spec: {errors}"),
        SceneError::Render { path, message } => format!("{path}: {message}"),
    }
}

fn build(doc: &Document) -> Result<Scene, String> {
    build_scene_with(&doc.spec, &doc.data, &doc.state, &view_of(doc), &doc.style)
        .map_err(scene_error_text)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SlotPayload {
    fields: Vec<String>,
    tuples: Vec<Vec<serde_json::Value>>,
}

fn scalar_from_json(value: serde_json::Value) -> Result<Datum, String> {
    match value {
        serde_json::Value::Null => Ok(Datum::Null),
        serde_json::Value::Bool(flag) => Ok(Datum::Bool(flag)),
        serde_json::Value::Number(number) => Ok(Datum::Number(
            number
                .as_f64()
                .ok_or_else(|| "slot: number is not finite".to_string())?,
        )),
        serde_json::Value::String(text) => Ok(Datum::Str(text)),
        _ => Err("slot: values must be scalar".to_string()),
    }
}

fn slot_from_js(value: &JsValue) -> Result<Option<LinkSlot>, String> {
    if value.is_null() || value.is_undefined() {
        return Ok(None);
    }
    if let Some(text) = value.as_string() {
        return link_slot_from_json(&text)
            .map(Some)
            .map_err(|error| error.to_string());
    }
    let payload: SlotPayload = from_js(value, "slot")?;
    let mut tuples = Vec::with_capacity(payload.tuples.len());
    for tuple in payload.tuples {
        let mut converted = Vec::with_capacity(tuple.len());
        for value in tuple {
            converted.push(scalar_from_json(value)?);
        }
        tuples.push(converted);
    }
    Ok(Some(LinkSlot {
        fields: payload.fields,
        tuples,
    }))
}

fn slot_json(slot: &LinkSlot) -> serde_json::Value {
    serde_json::json!({
        "fields": slot.fields,
        "tuples": slot
            .tuples
            .iter()
            .map(|tuple| tuple.iter().map(datum_json).collect::<Vec<_>>())
            .collect::<Vec<_>>(),
    })
}

fn fields_from_js(value: &JsValue) -> Result<Vec<String>, String> {
    match js_to_json(value, "fields")? {
        serde_json::Value::String(field) => Ok(vec![field]),
        serde_json::Value::Array(items) => {
            let mut fields = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    serde_json::Value::String(field) => fields.push(field),
                    _ => {
                        return Err("fields: expected a string or an array of strings".to_string());
                    }
                }
            }
            Ok(fields)
        }
        _ => Err("fields: expected a string or an array of strings".to_string()),
    }
}

fn device_scale() -> f64 {
    web_sys::window()
        .map(|window| window.device_pixel_ratio())
        .filter(|scale| scale.is_finite() && *scale > 0.0)
        .unwrap_or(1.0)
}

fn size_canvas(canvas: &HtmlCanvasElement, width: f64, height: f64) {
    let scale = device_scale();
    let pixel_width = (width * scale).round().max(1.0) as u32;
    let pixel_height = (height * scale).round().max(1.0) as u32;
    canvas.set_width(pixel_width);
    canvas.set_height(pixel_height);
}

fn css_color(color: fof::Color) -> String {
    if color.a == 255 {
        format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
    } else {
        format!(
            "rgba({},{},{},{})",
            color.r,
            color.g,
            color.b,
            f64::from(color.a) / 255.0
        )
    }
}

fn trace_path(ctx: &CanvasRenderingContext2d, points: &[(f64, f64)], close: bool) {
    ctx.begin_path();
    let mut iter = points.iter();
    if let Some(&(x, y)) = iter.next() {
        ctx.move_to(x, y);
    }
    for &(x, y) in iter {
        ctx.line_to(x, y);
    }
    if close {
        ctx.close_path();
    }
}

fn paint_context(context: &Context) {
    let ctx = &context.ctx;
    let scene = &context.scene;
    let style = &context.doc.style;
    let scale = device_scale();
    let _ = ctx.set_transform(scale, 0.0, 0.0, scale, 0.0, 0.0);
    ctx.clear_rect(0.0, 0.0, context.doc.width, context.doc.height);
    let mut clipped = false;
    for (index, element) in scene.elements.iter().enumerate() {
        if !clipped
            && index == scene.first_mark_element
            && context.doc.state.zoom.is_some()
            && let Some((left, top, right, bottom)) = scene.plot_clip
        {
            ctx.save();
            ctx.begin_path();
            ctx.rect(left, top, right - left, bottom - top);
            ctx.clip();
            clipped = true;
        }
        match element {
            fof::Element::Rect {
                x,
                y,
                width,
                height,
                fill,
                stroke,
                stroke_width,
            } => {
                if let Some(fill) = fill {
                    ctx.set_fill_style_str(&css_color(*fill));
                    ctx.fill_rect(*x, *y, *width, *height);
                }
                if let Some(stroke) = stroke
                    && *stroke_width > 0.0
                {
                    ctx.set_stroke_style_str(&css_color(*stroke));
                    ctx.set_line_width(*stroke_width);
                    ctx.stroke_rect(*x, *y, *width, *height);
                }
            }
            fof::Element::Line {
                x1,
                y1,
                x2,
                y2,
                stroke,
                stroke_width,
            } => {
                ctx.begin_path();
                ctx.move_to(*x1, *y1);
                ctx.line_to(*x2, *y2);
                ctx.set_stroke_style_str(&css_color(*stroke));
                ctx.set_line_width(*stroke_width);
                ctx.set_line_cap("round");
                ctx.stroke();
            }
            fof::Element::Polyline {
                points,
                stroke,
                stroke_width,
            } => {
                trace_path(ctx, points, false);
                ctx.set_stroke_style_str(&css_color(*stroke));
                ctx.set_line_width(*stroke_width);
                ctx.set_line_cap("round");
                ctx.set_line_join("round");
                ctx.stroke();
            }
            fof::Element::Polygon { points, fill } => {
                trace_path(ctx, points, true);
                ctx.set_fill_style_str(&css_color(*fill));
                ctx.fill();
            }
            fof::Element::Circle { cx, cy, r, fill } => {
                ctx.begin_path();
                let _ = ctx.arc(*cx, *cy, *r, 0.0, std::f64::consts::TAU);
                ctx.set_fill_style_str(&css_color(*fill));
                ctx.fill();
            }
            fof::Element::Text {
                x,
                y,
                text,
                anchor,
                size,
                fill,
            } => {
                ctx.set_font(&format!("{size}px {}", style.font_family));
                ctx.set_fill_style_str(&css_color(*fill));
                ctx.set_text_align(match anchor {
                    fof::TextAnchor::Start => "left",
                    fof::TextAnchor::Middle => "center",
                    fof::TextAnchor::End => "right",
                });
                ctx.set_text_baseline("middle");
                let _ = ctx.fill_text(text, *x, *y);
            }
        }
    }
    if clipped {
        ctx.restore();
    }
    if let Some(axis) = context.hover_axis {
        let channel = match axis {
            LayoutAxis::X => "x",
            LayoutAxis::Y => "y",
        };
        if let Some(info) = scene.axes.iter().find(|info| info.channel == channel) {
            let ((x1, y1), (x2, y2)) = info.line;
            ctx.begin_path();
            ctx.move_to(x1, y1);
            ctx.line_to(x2, y2);
            ctx.set_stroke_style_str(&css_color(
                style.hover_color.unwrap_or(style.axis_color),
            ));
            ctx.set_line_width((style.axis_width.max(1.0)) * 2.0);
            ctx.set_line_cap("round");
            ctx.stroke();
        }
    }
}

fn set_reader_state(context: &mut Context, next_state: ReaderState) -> bool {
    if next_state == context.doc.state {
        return false;
    }
    let previous = context.doc.state.clone();
    context.doc.state = next_state;
    match build(&context.doc) {
        Ok(scene) => {
            context.scene = scene;
            context.transition = None;
            clear_error(context);
            paint_context(context);
            true
        }
        Err(message) => {
            context.doc.state = previous;
            report_error(context, &message);
            false
        }
    }
}

fn report_error(context: &Context, message: &str) {
    let _ = context.host.set_attribute("data-fof-error", message);
}

fn clear_error(context: &Context) {
    let _ = context.host.remove_attribute("data-fof-error");
}

fn datum_json(datum: &Datum) -> serde_json::Value {
    match datum {
        Datum::Null => serde_json::Value::Null,
        Datum::Bool(value) => serde_json::json!(value),
        Datum::Number(value) => serde_json::json!(value),
        Datum::Str(value) => serde_json::json!(value),
    }
}

fn row_json(row: &EventRow) -> serde_json::Value {
    let mut fields = serde_json::Map::new();
    for (key, value) in &row.fields {
        fields.insert(key.clone(), datum_json(value));
    }
    serde_json::json!({
        "id": row.id,
        "series": row.series,
        "fields": fields,
    })
}

fn axis_json(axis: LayoutAxis) -> &'static str {
    match axis {
        LayoutAxis::X => "x",
        LayoutAxis::Y => "y",
    }
}

fn event_payload(event: &Event) -> (&'static str, serde_json::Value) {
    match event {
        Event::Hover { row, x, y } => (
            "hover",
            serde_json::json!({
                "type": "hover",
                "row": row.as_ref().map(row_json),
                "x": x,
                "y": y,
            }),
        ),
        Event::Leave => ("leave", serde_json::json!({"type": "leave"})),
        Event::Select {
            row,
            selection,
            x,
            y,
        } => (
            "select",
            serde_json::json!({
                "type": "select",
                "row": row.as_ref().map(row_json),
                "selection": selection,
                "x": x,
                "y": y,
            }),
        ),
        Event::Brush {
            axis,
            min,
            max,
            rows,
            start,
            end,
        } => (
            "brush",
            serde_json::json!({
                "type": "brush",
                "axis": axis_json(*axis),
                "min": min,
                "max": max,
                "rows": rows.iter().map(row_json).collect::<Vec<_>>(),
                "start": [start.0, start.1],
                "end": [end.0, end.1],
            }),
        ),
        Event::BrushPreview {
            axis,
            min,
            max,
            rows,
            start,
            end,
        } => (
            "brush_preview",
            serde_json::json!({
                "type": "brush_preview",
                "axis": axis_json(*axis),
                "min": min,
                "max": max,
                "rows": rows.iter().map(row_json).collect::<Vec<_>>(),
                "start": [start.0, start.1],
                "end": [end.0, end.1],
            }),
        ),
        Event::Focus { row } => (
            "focus",
            serde_json::json!({
                "type": "focus",
                "row": row.as_ref().map(row_json),
            }),
        ),
        Event::Activate {
            row,
            selection,
            extend,
        } => (
            "activate",
            serde_json::json!({
                "type": "activate",
                "row": row.as_ref().map(row_json),
                "selection": selection,
                "extend": extend,
            }),
        ),
        Event::LegendToggle {
            series,
            hidden,
            hidden_series,
        } => (
            "legend_toggle",
            serde_json::json!({
                "type": "legend_toggle",
                "series": series,
                "hidden": hidden,
                "hidden_series": hidden_series,
            }),
        ),
        Event::Zoom { axis, zoom } => (
            "zoom",
            serde_json::json!({
                "type": "zoom",
                "axis": axis_json(*axis),
                "zoom": zoom
                    .as_ref()
                    .and_then(|zoom| serde_json::to_value(zoom).ok())
                    .unwrap_or(serde_json::Value::Null),
            }),
        ),
    }
}

fn send_event(hooks: &JsValue, event: &Event) {
    let Some(send) = js_sys::Reflect::get(hooks, &JsValue::from_str("send"))
        .ok()
        .and_then(|value| value.dyn_into::<js_sys::Function>().ok())
    else {
        return;
    };
    let (name, payload) = event_payload(event);
    let args = js_sys::Array::new();
    args.push(&JsValue::from_str(name));
    args.push(&json_to_js(&payload));
    let _ = js_sys::Reflect::apply(&send, hooks, &args);
}

fn dispatch_events(id: u32, events: Vec<Event>) {
    if events.is_empty() {
        return;
    }
    let hooks = CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&id)
            .map(|context| context.hooks.clone())
    });
    if let Some(hooks) = hooks {
        for event in &events {
            send_event(&hooks, event);
        }
    }
}

fn pointer_input(context: &mut Context, pointer: PointerEvent) -> Vec<Event> {
    let (next_state, event_list) = events(&context.scene, &pointer, &context.doc.state);
    if next_state == context.doc.state && event_list.is_empty() {
        return Vec::new();
    }
    let previous = context.doc.state.clone();
    context.doc.state = next_state;
    match build(&context.doc) {
        Ok(scene) => {
            context.scene = scene;
            context.transition = None;
            clear_error(context);
            paint_context(context);
            event_list
        }
        Err(message) => {
            context.doc.state = previous;
            report_error(context, &message);
            Vec::new()
        }
    }
}

fn legend_click_input(
    context: &mut Context,
    x: f64,
    y: f64,
    origin: (f64, f64),
    orientation: LegendOrientation,
    tolerance: f64,
) -> Option<Event> {
    let (next_state, event) = toggle_legend(
        &context.scene,
        &context.doc.style,
        origin,
        orientation,
        tolerance,
        (x, y),
        &context.doc.state,
    );
    apply_legend_toggle(context, next_state, event)
}

fn legend_click_wrapped_input(
    context: &mut Context,
    x: f64,
    y: f64,
    origin: (f64, f64),
    max_width: f64,
    tolerance: f64,
) -> Option<Event> {
    let (next_state, event) = toggle_legend_wrapped(
        &context.scene,
        &context.doc.style,
        origin,
        max_width,
        tolerance,
        (x, y),
        &context.doc.state,
    );
    apply_legend_toggle(context, next_state, event)
}

fn apply_legend_toggle(
    context: &mut Context,
    next_state: ReaderState,
    event: Option<Event>,
) -> Option<Event> {
    let event = event?;
    if next_state == context.doc.state {
        return Some(event);
    }
    let previous = context.doc.state.clone();
    context.doc.state = next_state;
    match build(&context.doc) {
        Ok(scene) => {
            context.scene = scene;
            context.transition = None;
            clear_error(context);
            paint_context(context);
            Some(event)
        }
        Err(message) => {
            context.doc.state = previous;
            report_error(context, &message);
            None
        }
    }
}

fn parse_key(name: &str) -> Option<Key> {
    match name {
        "ArrowRight" => Some(Key::ArrowRight),
        "ArrowLeft" => Some(Key::ArrowLeft),
        "ArrowDown" => Some(Key::ArrowDown),
        "ArrowUp" => Some(Key::ArrowUp),
        "Home" => Some(Key::Home),
        "End" => Some(Key::End),
        "Enter" => Some(Key::Enter),
        " " | "Space" | "Spacebar" => Some(Key::Space),
        "Escape" => Some(Key::Escape),
        _ => None,
    }
}

fn key_input(context: &mut Context, key: Key, extend: bool) -> Vec<Event> {
    let (next_state, event_list) = key_event(&context.scene, key, extend, &context.doc.state);
    if next_state == context.doc.state && event_list.is_empty() {
        return Vec::new();
    }
    let previous = context.doc.state.clone();
    context.doc.state = next_state;
    match build(&context.doc) {
        Ok(scene) => {
            context.scene = scene;
            context.transition = None;
            clear_error(context);
            paint_context(context);
            event_list
        }
        Err(message) => {
            context.doc.state = previous;
            report_error(context, &message);
            Vec::new()
        }
    }
}

/// Handle a keyboard key (DOM `KeyboardEvent.key` names: `ArrowRight`, `ArrowLeft`, `ArrowDown`,
/// `ArrowUp`, `Home`, `End`, `Enter`, `Space`/`" "`, `Escape`) as accessible row navigation /
/// activation. Updates focus/selection state, repaints and emits `focus`/`activate` events.
#[wasm_bindgen]
pub fn key(id: u32, key: &str, extend: bool) -> Result<(), JsValue> {
    let parsed = parse_key(key).ok_or_else(|| err(format!("fof: unknown key {key:?}")))?;
    let events = with_context(id, |context| key_input(context, parsed, extend));
    match events {
        Some(events) => {
            dispatch_events(id, events);
            Ok(())
        }
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

fn with_context<R>(id: u32, f: impl FnOnce(&mut Context) -> R) -> Option<R> {
    CONTEXTS.with(|contexts| contexts.borrow_mut().get_mut(&id).map(f))
}

fn orientation_from_horizontal(horizontal: bool) -> LegendOrientation {
    if horizontal {
        LegendOrientation::Horizontal
    } else {
        LegendOrientation::Vertical
    }
}

fn next_id() -> u32 {
    NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id.wrapping_add(1).max(1));
        id
    })
}

fn apply_delta(document: &mut Document, delta: &Delta) -> Result<(), String> {
    if let Some(spec) = &delta.spec {
        let reset_data = delta.data.is_none() && delta.row_delta.is_none();
        document.spec = spec.clone();
        if reset_data {
            document.data = spec.data.clone();
        }
    }
    if let Some(data) = &delta.data {
        document.data = data.clone();
    }
    if let Some(row_delta) = &delta.row_delta {
        document
            .data
            .apply_delta(row_delta)
            .map_err(|errors| format!("row_delta: {errors}"))?;
    }
    if let Some(state) = &delta.state {
        document.state = state.clone();
    }
    if let Some(style) = &delta.style {
        document.style = style.clone();
    }
    Ok(())
}

/// Mount the FoF Addon module: creates a canvas inside `el`, renders the payload and wires
/// pointer interaction. `options` carries `{ style, margin }`.
#[wasm_bindgen]
pub fn mount(
    el: HtmlElement,
    data: JsValue,
    host: JsValue,
    options: JsValue,
) -> Result<u32, JsValue> {
    let payload: MountPayload = from_js(&data, "data").map_err(err)?;
    let options: ModuleOptions = from_js(&options, "options").map_err(err)?;
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or_else(|| err("fof: no document"))?;
    let canvas: HtmlCanvasElement = document
        .create_element("canvas")
        .map_err(|_| err("fof: cannot create canvas"))?
        .dyn_into()
        .map_err(|_| err("fof: created element is not a canvas"))?;
    let style = canvas.style();
    let _ = style.set_property("width", "100%");
    let _ = style.set_property("height", "100%");
    let _ = style.set_property("display", "block");
    let _ = canvas.set_attribute("data-fof-canvas", "");
    el.append_child(&canvas)
        .map_err(|_| err("fof: cannot append canvas"))?;
    let ctx: CanvasRenderingContext2d = canvas
        .get_context("2d")
        .map_err(|_| err("fof: cannot ask for a 2d context"))?
        .ok_or_else(|| err("fof: 2d context unavailable"))?
        .dyn_into()
        .map_err(|_| err("fof: 2d context has the wrong type"))?;
    let width = f64::from(el.client_width()).max(1.0);
    let height = f64::from(el.client_height()).max(1.0);
    let initial_data = payload.data.unwrap_or_else(|| payload.spec.data.clone());
    let document_state = Document {
        spec: payload.spec,
        data: initial_data,
        state: payload.state,
        style: options.style,
        margin: options.margin,
        width,
        height,
    };
    let scene = build(&document_state).map_err(err)?;
    size_canvas(&canvas, width, height);
    let id = next_id();

    let move_cb = Closure::<dyn FnMut(WebPointerEvent)>::new(move |event: WebPointerEvent| {
        let x = f64::from(event.offset_x());
        let y = f64::from(event.offset_y());
        let events = with_context(id, |context| {
            let next_axis = axis_at_pixel(&context.scene, x, y);
            if context.hover_axis != next_axis {
                context.hover_axis = next_axis;
                paint_context(context);
            }
            if let Some((start_x, start_y)) = context.drag_start
                && context.scene.controls.interaction.brush.is_some()
                && (x - start_x).hypot(y - start_y) >= 4.0
            {
                return pointer_input(
                    context,
                    PointerEvent::BrushPreview {
                        start: (start_x, start_y),
                        end: (x, y),
                    },
                );
            }
            pointer_input(context, PointerEvent::Move { x, y })
        });
        dispatch_events(id, events.unwrap_or_default());
    });
    let leave_cb = Closure::<dyn FnMut(WebPointerEvent)>::new(move |_event: WebPointerEvent| {
        let events = with_context(id, |context| {
            if context.hover_axis.is_some() {
                context.hover_axis = None;
                paint_context(context);
            }
            pointer_input(context, PointerEvent::Leave)
        });
        dispatch_events(id, events.unwrap_or_default());
    });
    let down_cb = Closure::<dyn FnMut(WebPointerEvent)>::new(move |event: WebPointerEvent| {
        let x = f64::from(event.offset_x());
        let y = f64::from(event.offset_y());
        with_context(id, |context| context.drag_start = Some((x, y)));
    });
    let up_cb = Closure::<dyn FnMut(WebPointerEvent)>::new(move |event: WebPointerEvent| {
        let x = f64::from(event.offset_x());
        let y = f64::from(event.offset_y());
        let extend = event.shift_key() || event.ctrl_key() || event.meta_key();
        let events = with_context(id, |context| {
            if let Some((start_x, start_y)) = context.drag_start.take() {
                let dragged = (x - start_x).hypot(y - start_y) >= 4.0;
                if dragged && context.scene.controls.interaction.brush.is_some() {
                    return pointer_input(
                        context,
                        PointerEvent::Brush {
                            start: (start_x, start_y),
                            end: (x, y),
                        },
                    );
                }
            }
            pointer_input(context, PointerEvent::Click { x, y, extend })
        });
        dispatch_events(id, events.unwrap_or_default());
    });
    let wheel_cb = Closure::<dyn FnMut(WebWheelEvent)>::new(move |event: WebWheelEvent| {
        let x = f64::from(event.offset_x());
        let y = f64::from(event.offset_y());
        let delta = event.delta_y();
        if !delta.is_finite() || delta == 0.0 {
            return;
        }
        let factor = (delta * 0.0015).exp().clamp(0.2, 5.0);
        let result = with_context(id, |context| {
            let axis = axis_at_pixel(&context.scene, x, y)?;
            let pixel = match axis {
                LayoutAxis::X => x,
                LayoutAxis::Y => y,
            };
            let next = zoom_axis_at_pixel(&context.scene, &context.doc.state, axis, pixel, factor)?;
            if !set_reader_state(context, next) {
                return None;
            }
            event.prevent_default();
            Some((axis, context.doc.state.zoom.clone()))
        });
        if let Some((axis, zoom)) = result.flatten() {
            dispatch_events(id, vec![Event::Zoom { axis, zoom }]);
        }
    });
    let dblclick_cb = Closure::<dyn FnMut(WebMouseEvent)>::new(move |event: WebMouseEvent| {
        let x = f64::from(event.offset_x());
        let y = f64::from(event.offset_y());
        let result = with_context(id, |context| {
            let axis = axis_at_pixel(&context.scene, x, y)?;
            let next = reset_axis_zoom(&context.doc.state, axis);
            if !set_reader_state(context, next) {
                return None;
            }
            event.prevent_default();
            Some((axis, context.doc.state.zoom.clone()))
        });
        if let Some((axis, zoom)) = result.flatten() {
            dispatch_events(id, vec![Event::Zoom { axis, zoom }]);
        }
    });
    for (name, callback) in [
        (
            "pointermove",
            move_cb.as_ref().unchecked_ref::<js_sys::Function>(),
        ),
        (
            "pointerleave",
            leave_cb.as_ref().unchecked_ref::<js_sys::Function>(),
        ),
        (
            "pointerdown",
            down_cb.as_ref().unchecked_ref::<js_sys::Function>(),
        ),
        (
            "pointerup",
            up_cb.as_ref().unchecked_ref::<js_sys::Function>(),
        ),
    ] {
        canvas
            .add_event_listener_with_callback(name, callback)
            .map_err(|_| err("fof: cannot wire pointer events"))?;
    }
    let wheel_fn = wheel_cb.as_ref().unchecked_ref::<js_sys::Function>();
    let wheel_options = web_sys::AddEventListenerOptions::new();
    wheel_options.set_passive(false);
    canvas
        .add_event_listener_with_callback_and_add_event_listener_options(
            "wheel",
            wheel_fn,
            &wheel_options,
        )
        .map_err(|_| err("fof: cannot wire wheel event"))?;
    canvas
        .add_event_listener_with_callback(
            "dblclick",
            dblclick_cb
                .as_ref()
                .unchecked_ref::<js_sys::Function>(),
        )
        .map_err(|_| err("fof: cannot wire dblclick event"))?;
    let context = Context {
        host: el,
        canvas,
        ctx,
        hooks: host,
        doc: document_state,
        scene,
        transition: None,
        drag_start: None,
        hover_axis: None,
        _listeners: vec![move_cb, leave_cb, down_cb, up_cb],
        _wheel_listeners: vec![wheel_cb],
        _dblclick_listeners: vec![dblclick_cb],
    };
    paint_context(&context);
    CONTEXTS.with(|contexts| {
        contexts.borrow_mut().insert(id, context);
    });
    Ok(id)
}

/// Apply one delta (`spec`, `data`, `row_delta`, `state`, `style` — any subset). The delta is atomic:
/// on error the previous document and scene stay.
#[wasm_bindgen]
pub fn apply(id: u32, delta: JsValue) -> Result<(), JsValue> {
    let parsed: Delta = from_js(&delta, "delta").map_err(err)?;
    let result = with_context(id, |context| -> Result<(), String> {
        let mut next = context.doc.clone();
        apply_delta(&mut next, &parsed)?;
        let scene = build(&next)?;
        context.doc = next;
        context.scene = scene;
        context.transition = None;
        clear_error(context);
        size_canvas(&context.canvas, context.doc.width, context.doc.height);
        paint_context(context);
        Ok(())
    });
    match result {
        Some(Ok(())) => Ok(()),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Full replacement of the mount payload (`spec`, `data?`, `state?`); style and margin stay.
#[wasm_bindgen]
pub fn update(id: u32, data: JsValue) -> Result<(), JsValue> {
    let payload: MountPayload = from_js(&data, "data").map_err(err)?;
    let result = with_context(id, |context| -> Result<(), String> {
        let mut next = context.doc.clone();
        next.spec = payload.spec.clone();
        next.data = payload
            .data
            .clone()
            .unwrap_or_else(|| payload.spec.data.clone());
        next.state = payload.state.clone();
        let scene = build(&next)?;
        context.doc = next;
        context.scene = scene;
        context.transition = None;
        clear_error(context);
        size_canvas(&context.canvas, context.doc.width, context.doc.height);
        paint_context(context);
        Ok(())
    });
    match result {
        Some(Ok(())) => Ok(()),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Start a row-driven transition from the context's current document to `{ spec, data?, state?,
/// duration_ms, easing? }`. Validates and paints progress 0 atomically; a zero duration still
/// requires a following `transition_at(ctx, 0)` to finish.
#[wasm_bindgen]
pub fn transition_start(id: u32, data: JsValue) -> Result<(), JsValue> {
    let payload: TransitionPayload = from_js(&data, "transition").map_err(err)?;
    let result = with_context(id, |context| -> Result<(), String> {
        let mut from_spec = context.doc.spec.clone();
        from_spec.data = context.doc.data.clone();
        let mut to_spec = payload.spec.clone();
        to_spec.data = payload
            .data
            .clone()
            .unwrap_or_else(|| payload.spec.data.clone());
        let state = payload
            .state
            .clone()
            .unwrap_or_else(|| context.doc.state.clone());
        let timing = TransitionTiming {
            duration_ms: payload.duration_ms,
            easing: payload.easing.into(),
        };
        let transition = Transition::new(
            from_spec,
            to_spec,
            view_of(&context.doc),
            context.doc.style.clone(),
            state,
            timing,
        )
        .map_err(scene_error_text)?;
        let transition = match payload.baselines.clone() {
            Some(baselines) => transition
                .with_baselines(TransitionBaselines {
                    enter: baselines.enter,
                    exit: baselines.exit,
                })
                .map_err(scene_error_text)?,
            None => transition,
        };
        let scene = transition.at(0.0).map_err(scene_error_text)?;
        context.transition = Some(ActiveTransition::Rows(transition));
        context.scene = scene;
        clear_error(context);
        paint_context(context);
        Ok(())
    });
    match result {
        Some(Ok(())) => Ok(()),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Start a row-driven transition from the context's committed document to the frame produced by
/// applying `delta` to its rows: `{ delta, duration_ms, easing?, baselines? }`. Uses the same
/// validation, progress-0 painting and completion rules as `transition_start`.
#[wasm_bindgen]
pub fn transition_delta(id: u32, data: JsValue) -> Result<(), JsValue> {
    let payload: TransitionDeltaPayload = from_js(&data, "transition").map_err(err)?;
    let result = with_context(id, |context| -> Result<(), String> {
        let mut from_spec = context.doc.spec.clone();
        from_spec.data = context.doc.data.clone();
        let timing = TransitionTiming {
            duration_ms: payload.duration_ms,
            easing: payload.easing.into(),
        };
        let transition = Transition::from_delta(
            &from_spec,
            &payload.delta,
            view_of(&context.doc),
            context.doc.style.clone(),
            context.doc.state.clone(),
            timing,
        )
        .map_err(scene_error_text)?;
        let transition = match payload.baselines.clone() {
            Some(baselines) => transition
                .with_baselines(TransitionBaselines {
                    enter: baselines.enter,
                    exit: baselines.exit,
                })
                .map_err(scene_error_text)?,
            None => transition,
        };
        let scene = transition.at(0.0).map_err(scene_error_text)?;
        context.transition = Some(ActiveTransition::Rows(transition));
        context.scene = scene;
        clear_error(context);
        paint_context(context);
        Ok(())
    });
    match result {
        Some(Ok(())) => Ok(()),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Start a cross-spec scene morph transition from the context's committed document to
/// `{ spec, data?, state?, duration_ms, easing? }`. Non-data spec structure may differ (for
/// example bar to point) when the two built scenes are morphable; paints progress 0 atomically.
#[wasm_bindgen]
pub fn morph_transition_start(id: u32, data: JsValue) -> Result<(), JsValue> {
    let payload: MorphTransitionPayload = from_js(&data, "transition").map_err(err)?;
    let result = with_context(id, |context| -> Result<(), String> {
        let mut from_spec = context.doc.spec.clone();
        from_spec.data = context.doc.data.clone();
        let mut to_spec = payload.spec.clone();
        to_spec.data = payload
            .data
            .clone()
            .unwrap_or_else(|| payload.spec.data.clone());
        let state = payload
            .state
            .clone()
            .unwrap_or_else(|| context.doc.state.clone());
        let timing = TransitionTiming {
            duration_ms: payload.duration_ms,
            easing: payload.easing.into(),
        };
        let transition = MorphTransition::new(
            from_spec,
            to_spec,
            view_of(&context.doc),
            context.doc.style.clone(),
            state,
            timing,
        )
        .map_err(scene_error_text)?;
        let scene = transition.at(0.0).map_err(scene_error_text)?;
        context.transition = Some(ActiveTransition::Morph(transition));
        context.scene = scene;
        clear_error(context);
        paint_context(context);
        Ok(())
    });
    match result {
        Some(Ok(())) => Ok(()),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Paint the active transition frame (row-driven or scene morph) at an elapsed time in
/// milliseconds. Returns `true` when the transition has finished (the target document is
/// committed); further calls then fail until a new transition starts.
#[wasm_bindgen]
pub fn transition_at(id: u32, elapsed_ms: f64) -> Result<bool, JsValue> {
    let result = with_context(id, |context| -> Result<bool, String> {
        let Some(active) = context.transition.clone() else {
            return Err("fof: no active transition".to_string());
        };
        let scene = match &active {
            ActiveTransition::Rows(transition) => {
                transition.at(elapsed_ms).map_err(scene_error_text)?
            }
            ActiveTransition::Morph(transition) => {
                transition.at(elapsed_ms).map_err(scene_error_text)?
            }
        };
        let (duration_ms, to, state) = match &active {
            ActiveTransition::Rows(transition) => (
                transition.timing.duration_ms,
                &transition.to,
                &transition.state,
            ),
            ActiveTransition::Morph(transition) => (
                transition.timing.duration_ms,
                &transition.to,
                &transition.state,
            ),
        };
        let finished = duration_ms == 0.0 || elapsed_ms >= duration_ms;
        if finished {
            context.doc.spec = to.clone();
            context.doc.data = to.data.clone();
            context.doc.state = state.clone();
            context.transition = None;
        }
        context.scene = scene;
        clear_error(context);
        paint_context(context);
        Ok(finished)
    });
    match result {
        Some(Ok(finished)) => Ok(finished),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Cancel an active transition and repaint the committed document.
#[wasm_bindgen]
pub fn transition_cancel(id: u32) -> Result<(), JsValue> {
    let result = with_context(id, |context| -> Result<(), String> {
        context.transition = None;
        let scene = build(&context.doc)?;
        context.scene = scene;
        clear_error(context);
        paint_context(context);
        Ok(())
    });
    match result {
        Some(Ok(())) => Ok(()),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Accessible table readout of the current scene's visible rows (columns, aligned rows, row ids
/// and a deterministic structural summary). Matches core `Scene::accessible_table`.
#[wasm_bindgen]
pub fn accessible_table(id: u32) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        let table = context.scene.accessible_table();
        serde_json::to_value(&table).map_err(|error| error.to_string())
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Validate a spec object against the grammar without mounting it. Returns
/// `{ ok: bool, diagnostics: [{ path, code, message }] }` in deterministic order; malformed
/// spec values reject with a `spec: ...` error.
#[wasm_bindgen]
pub fn validate(spec: JsValue) -> Result<JsValue, JsValue> {
    let parsed: Spec = from_js(&spec, "spec").map_err(err)?;
    match fof::validate(&parsed) {
        Ok(()) => Ok(json_to_js(&serde_json::json!({
            "ok": true,
            "diagnostics": [],
        }))),
        Err(errors) => {
            let diagnostics: Vec<serde_json::Value> = errors
                .into_vec()
                .into_iter()
                .map(|diagnostic| {
                    serde_json::json!({
                        "path": diagnostic.path.to_string(),
                        "code": diagnostic.code.as_str(),
                        "message": diagnostic.message,
                    })
                })
                .collect();
            Ok(json_to_js(&serde_json::json!({
                "ok": false,
                "diagnostics": diagnostics,
            })))
        }
    }
}

/// JSON Schema of the `Spec` grammar as a JSON string (mirrors core `spec_schema()`).
#[wasm_bindgen]
pub fn spec_schema() -> Result<String, JsValue> {
    serde_json::to_string(&fof::spec_schema()).map_err(|error| err(format!("fof: {error}")))
}

/// JSON Schema of `ReaderState` as a JSON string (mirrors core `state_schema()`).
#[wasm_bindgen]
pub fn state_schema() -> Result<String, JsValue> {
    serde_json::to_string(&fof::state_schema()).map_err(|error| err(format!("fof: {error}")))
}

/// Rasterize the current scene to PNG bytes using the caller-supplied font data.
/// Mirrors core `to_png(scene, font_data)`; invalid font or unknown context rejects.
#[wasm_bindgen]
pub fn png(id: u32, font_data: &[u8]) -> Result<js_sys::Uint8Array, JsValue> {
    match with_context(id, |context| {
        fof::to_png(&context.scene, font_data).map_err(|error| error.to_string())
    }) {
        Some(Ok(bytes)) => Ok(js_sys::Uint8Array::from(bytes.as_slice())),
        Some(Err(message)) => Err(err(format!("fof: {message}"))),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Rasterize the current scene to PNG bytes scaled by `scale` (view pixels multiplied).
/// Mirrors core `to_png_scaled` (ADR 0059); invalid scale, invalid font or unknown context
/// rejects.
#[wasm_bindgen]
pub fn png_scaled(id: u32, font_data: &[u8], scale: f64) -> Result<js_sys::Uint8Array, JsValue> {
    match with_context(id, |context| {
        fof::to_png_scaled(&context.scene, font_data, scale).map_err(|error| error.to_string())
    }) {
        Some(Ok(bytes)) => Ok(js_sys::Uint8Array::from(bytes.as_slice())),
        Some(Err(message)) => Err(err(format!("fof: {message}"))),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Rasterize the current scene to PNG bytes with its wrapped horizontal legend appended at
/// `(origin_x, origin_y)` within `max_width` pixels (M71, ADR 0077).
#[wasm_bindgen]
pub fn png_legend_wrapped(
    id: u32,
    font_data: &[u8],
    origin_x: f64,
    origin_y: f64,
    max_width: f64,
) -> Result<js_sys::Uint8Array, JsValue> {
    match with_context(id, |context| {
        fof::to_png_with_legend_wrapped(
            &context.scene,
            &context.doc.style,
            font_data,
            (origin_x, origin_y),
            max_width,
        )
        .map_err(|error| error.to_string())
    }) {
        Some(Ok(bytes)) => Ok(js_sys::Uint8Array::from(bytes.as_slice())),
        Some(Err(message)) => Err(err(format!("fof: {message}"))),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Rasterize the current scene to PNG bytes with its wrapped horizontal legend at
/// `(origin_x, origin_y)` within `max_width` pixels, scaled by `scale` (M71, ADR 0077).
#[wasm_bindgen]
pub fn png_legend_wrapped_scaled(
    id: u32,
    font_data: &[u8],
    origin_x: f64,
    origin_y: f64,
    max_width: f64,
    scale: f64,
) -> Result<js_sys::Uint8Array, JsValue> {
    match with_context(id, |context| {
        fof::to_png_with_legend_wrapped_scaled(
            &context.scene,
            &context.doc.style,
            font_data,
            (origin_x, origin_y),
            max_width,
            scale,
        )
        .map_err(|error| error.to_string())
    }) {
        Some(Ok(bytes)) => Ok(js_sys::Uint8Array::from(bytes.as_slice())),
        Some(Err(message)) => Err(err(format!("fof: {message}"))),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Rasterize the current scene to PNG bytes with its series legend appended at
/// `(origin_x, origin_y)` and scaled by `scale`. Mirrors core `to_png_with_legend_scaled`
/// (ADR 0059); invalid scale, invalid font or unknown context rejects.
#[wasm_bindgen]
pub fn png_legend_scaled(
    id: u32,
    font_data: &[u8],
    origin_x: f64,
    origin_y: f64,
    horizontal: bool,
    scale: f64,
) -> Result<js_sys::Uint8Array, JsValue> {
    let orientation = orientation_from_horizontal(horizontal);
    match with_context(id, |context| {
        fof::to_png_with_legend_scaled(
            &context.scene,
            &context.doc.style,
            font_data,
            (origin_x, origin_y),
            orientation,
            scale,
        )
        .map_err(|error| error.to_string())
    }) {
        Some(Ok(bytes)) => Ok(js_sys::Uint8Array::from(bytes.as_slice())),
        Some(Err(message)) => Err(err(format!("fof: {message}"))),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Rasterize the current scene to PNG bytes with its series legend appended at
/// `(origin_x, origin_y)` using caller-supplied font bytes. Mirrors core `to_png_with_legend`
/// (ADR 0056); invalid font or unknown context rejects.
#[wasm_bindgen]
pub fn png_legend(
    id: u32,
    font_data: &[u8],
    origin_x: f64,
    origin_y: f64,
    horizontal: bool,
) -> Result<js_sys::Uint8Array, JsValue> {
    let orientation = orientation_from_horizontal(horizontal);
    match with_context(id, |context| {
        fof::to_png_with_legend(
            &context.scene,
            &context.doc.style,
            font_data,
            (origin_x, origin_y),
            orientation,
        )
        .map_err(|error| error.to_string())
    }) {
        Some(Ok(bytes)) => Ok(js_sys::Uint8Array::from(bytes.as_slice())),
        Some(Err(message)) => Err(err(format!("fof: {message}"))),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Export the current scene as a self-contained SVG document using the stored style (font
/// family token). Mirrors core `to_svg(scene, style)`; unknown context rejects.
#[wasm_bindgen]
pub fn svg(id: u32) -> Result<String, JsValue> {
    match with_context(id, |context| {
        fof::to_svg(&context.scene, &context.doc.style)
    }) {
        Some(text) => Ok(text),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Export the current scene as SVG with its series legend appended at `(origin_x, origin_y)`
/// (horizontal when `horizontal`, vertical otherwise). Mirrors core `to_svg_with_legend` (ADR
/// 0056); unknown context rejects.
#[wasm_bindgen]
pub fn svg_legend(
    id: u32,
    origin_x: f64,
    origin_y: f64,
    horizontal: bool,
) -> Result<String, JsValue> {
    let orientation = orientation_from_horizontal(horizontal);
    match with_context(id, |context| {
        fof::to_svg_with_legend(
            &context.scene,
            &context.doc.style,
            (origin_x, origin_y),
            orientation,
        )
    }) {
        Some(text) => Ok(text),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Export the current scene as SVG with its wrapped horizontal legend appended at
/// `(origin_x, origin_y)` within `max_width` pixels (M71, ADR 0077).
#[wasm_bindgen]
pub fn svg_legend_wrapped(
    id: u32,
    origin_x: f64,
    origin_y: f64,
    max_width: f64,
) -> Result<String, JsValue> {
    match with_context(id, |context| {
        fof::to_svg_with_legend_wrapped(
            &context.scene,
            &context.doc.style,
            (origin_x, origin_y),
            max_width,
        )
    }) {
        Some(text) => Ok(text),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Export the accessible data table as a Markdown table (M85, ADR 0091). Unknown context
/// rejects.
#[wasm_bindgen]
pub fn markdown(id: u32) -> Result<String, JsValue> {
    match with_context(id, |context| context.scene.to_markdown()) {
        Some(text) => Ok(text),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Export the accessible data table as an HTML `<table>` (M97, ADR 0103). Unknown context
/// rejects.
#[wasm_bindgen]
pub fn html(id: u32) -> Result<String, JsValue> {
    match with_context(id, |context| context.scene.to_html()) {
        Some(text) => Ok(text),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Export the accessible data table as CSV text with header row and RFC 4180 quoting (M74,
/// ADR 0080). Unknown context rejects.
#[wasm_bindgen]
pub fn csv(id: u32) -> Result<String, JsValue> {
    match with_context(id, |context| context.scene.to_csv()) {
        Some(text) => Ok(text),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Snapshot the current scene (paint list plus all introspection data: scales, axes, marks,
/// controls, readout, rows, encoding) as JSON for hosts, tests and agents. Returns the same
/// object shape as core `scene_to_json`.
#[wasm_bindgen]
pub fn scene_json(id: u32) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        serde_json::to_value(&context.scene).map_err(|error| error.to_string())
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Continuous colour-scale legend data for the current scene (`{ field, min, max, log, stops,
/// ticks }`) or `null` when the colour channel is discrete or absent (M102, ADR 0108).
#[wasm_bindgen]
pub fn color_legend(id: u32) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| {
        serde_json::to_value(&context.scene.controls.color_legend)
            .map_err(|error| error.to_string())
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Current effective reader state (`ReaderState` JSON; default fields omitted). Reflects
/// selection, hover, focus, brush, hidden series, presentation choices and overrides.
#[wasm_bindgen]
pub fn state_json(id: u32) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        serde_json::to_value(&context.doc.state).map_err(|error| error.to_string())
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Pixel position on a continuous position channel (`x`/`y`) for a data value. Returns `null`
/// for non-continuous scales, non-positive log values or an unknown context.
#[wasm_bindgen]
pub fn pixel_at_value(id: u32, channel: &str, value: f64) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        Ok(match context.scene.pixel_at_value(channel, value) {
            Some(pixel) => serde_json::json!(pixel),
            None => serde_json::Value::Null,
        })
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Data value on a continuous position channel (`x`/`y`) at a pixel, clamped to the scale's
/// range. Returns `null` for non-continuous scales or an unknown context.
#[wasm_bindgen]
pub fn value_at_pixel(id: u32, channel: &str, pixel: f64) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        Ok(match context.scene.value_at_pixel(channel, pixel) {
            Some(value) => serde_json::json!(value),
            None => serde_json::Value::Null,
        })
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Pixel position of a category centre on a band or point position channel. Returns `null` for
/// continuous scales, unknown labels or an unknown context.
#[wasm_bindgen]
pub fn pixel_at_label(id: u32, channel: &str, label: &str) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        Ok(match context.scene.pixel_at_label(channel, label) {
            Some(pixel) => serde_json::json!(pixel),
            None => serde_json::Value::Null,
        })
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Map normalised polar angle/radius fractions to a view pixel `[x, y]`. Returns `null` for
/// cartesian scenes or an unknown context.
#[wasm_bindgen]
pub fn polar_pixel_at(
    id: u32,
    angle_fraction: f64,
    radius_fraction: f64,
) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        Ok(
            match context
                .scene
                .polar_pixel_at(angle_fraction, radius_fraction)
            {
                Some((x, y)) => serde_json::json!([x, y]),
                None => serde_json::Value::Null,
            },
        )
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Map a polar category label and value to a view pixel `[x, y]`. Returns `null` for cartesian
/// scenes, unknown labels or an unknown context.
#[wasm_bindgen]
pub fn polar_pixel_at_label(id: u32, label: &str, value: f64) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        Ok(match context.scene.polar_pixel_at_label(label, value) {
            Some((x, y)) => serde_json::json!([x, y]),
            None => serde_json::Value::Null,
        })
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Category label containing a pixel on a band or point position channel, clamped to the first
/// or last category outside the range. Returns `null` for continuous scales or an unknown
/// context.
#[wasm_bindgen]
pub fn label_at_pixel(id: u32, channel: &str, pixel: f64) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        Ok(match context.scene.label_at_pixel(channel, pixel) {
            Some(label) => serde_json::json!(label),
            None => serde_json::Value::Null,
        })
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Hit test marks at view pixel `(x, y)` with the given tolerance. Returns the topmost hit
/// `{ mark, row_id, series }` or `null`.
#[wasm_bindgen]
pub fn mark_hit(id: u32, x: f64, y: f64, tolerance: f64) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        Ok(match context.scene.hit_test(x, y, tolerance) {
            Some(hit) => serde_json::json!({
                "mark": hit.mark,
                "row_id": hit.row,
                "series": hit.series,
            }),
            None => serde_json::Value::Null,
        })
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Hit test all marks at view pixel `(x, y)` with the given tolerance, in draw order (later
/// marks are on top). Returns an array of `{ mark, row_id, series }`.
#[wasm_bindgen]
pub fn mark_hits(id: u32, x: f64, y: f64, tolerance: f64) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        let hits = context
            .scene
            .hit_test_all(x, y, tolerance)
            .into_iter()
            .map(|hit| {
                serde_json::json!({
                    "mark": hit.mark,
                    "row_id": hit.row,
                    "series": hit.series,
                })
            })
            .collect::<Vec<_>>();
        Ok(serde_json::Value::Array(hits))
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Hit test axis chrome (labels, tick marks, baselines) at view pixel `(x, y)` with the given
/// tolerance. Returns `{ channel, part, label, value, position }` or `null`.
#[wasm_bindgen]
pub fn axis_hit(id: u32, x: f64, y: f64, tolerance: f64) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        Ok(
            match context
                .scene
                .hit_test_axis(x, y, &context.doc.style, tolerance)
            {
                Some(hit) => serde_json::json!({
                    "channel": hit.channel,
                    "part": match hit.part {
                        AxisPart::Line => "line",
                        AxisPart::Tick => "tick",
                        AxisPart::Label => "label",
                    },
                    "label": hit.label,
                    "value": hit.value,
                    "position": hit.position,
                }),
                None => serde_json::Value::Null,
            },
        )
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

fn legend_items_json(items: Vec<fof::LegendItemLayout>) -> serde_json::Value {
    let items = items
        .into_iter()
        .map(|item| {
            serde_json::json!({
                "series": item.series,
                "color": item.color.map(|color| serde_json::json!({
                    "r": color.r,
                    "g": color.g,
                    "b": color.b,
                    "a": color.a,
                })),
                "hidden": item.hidden,
                "x": item.x,
                "y": item.y,
                "width": item.width,
                "height": item.height,
                "swatch_x": item.swatch_x,
                "swatch_y": item.swatch_y,
                "swatch_size": item.swatch_size,
            })
        })
        .collect::<Vec<_>>();
    serde_json::Value::Array(items)
}

/// Lay out the series legend entries from `(x, y)` top-left, horizontally when `horizontal` is
/// true. Returns an array of `{ series, color, hidden, x, y, width, height, swatch_x, swatch_y,
/// swatch_size }`.
#[wasm_bindgen]
pub fn legend_layout(id: u32, x: f64, y: f64, horizontal: bool) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        let orientation = if horizontal {
            LegendOrientation::Horizontal
        } else {
            LegendOrientation::Vertical
        };
        let items = context
            .scene
            .legend_layout(&context.doc.style, (x, y), orientation);
        Ok(legend_items_json(items))
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Lay out the horizontal legend with row wrapping at `max_width` pixels from `x`.
/// Returns the same item shape as `legend_layout`.
#[wasm_bindgen]
pub fn legend_layout_wrapped(id: u32, x: f64, y: f64, max_width: f64) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        let items = context
            .scene
            .legend_layout_wrapped(&context.doc.style, (x, y), max_width);
        Ok(legend_items_json(items))
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Toggle a series' hidden state by clicking the wrapped horizontal legend at
/// `(origin_x, origin_y)` with width `max_width`.
#[wasm_bindgen]
pub fn legend_click_wrapped(
    id: u32,
    x: f64,
    y: f64,
    origin_x: f64,
    origin_y: f64,
    max_width: f64,
    tolerance: f64,
) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| {
        legend_click_wrapped_input(context, x, y, (origin_x, origin_y), max_width, tolerance)
    });
    match result {
        Some(Some(event)) => {
            let (_, payload) = event_payload(&event);
            dispatch_events(id, vec![event]);
            Ok(json_to_js(&payload))
        }
        Some(None) => Ok(JsValue::NULL),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Hit test the wrapped horizontal legend at `(origin_x, origin_y)` with width `max_width`.
#[wasm_bindgen]
pub fn legend_hit_wrapped(
    id: u32,
    x: f64,
    y: f64,
    origin_x: f64,
    origin_y: f64,
    max_width: f64,
    tolerance: f64,
) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        Ok(
            match context.scene.hit_test_legend_wrapped(
                x,
                y,
                &context.doc.style,
                (origin_x, origin_y),
                max_width,
                tolerance,
            ) {
                Some(hit) => serde_json::json!({
                    "index": hit.index,
                    "series": hit.series,
                    "hidden": hit.hidden,
                }),
                None => serde_json::Value::Null,
            },
        )
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Toggle a series' hidden state by clicking the legend laid out at `(origin_x, origin_y)`.
/// Returns the `legend_toggle` payload (`{ type, series, hidden, hidden_series }`) or `null`
/// when no legend entry was hit; also emits the same event to the host and repaints.
#[wasm_bindgen]
pub fn legend_click(
    id: u32,
    x: f64,
    y: f64,
    origin_x: f64,
    origin_y: f64,
    horizontal: bool,
    tolerance: f64,
) -> Result<JsValue, JsValue> {
    let orientation = if horizontal {
        LegendOrientation::Horizontal
    } else {
        LegendOrientation::Vertical
    };
    let result = with_context(id, |context| {
        legend_click_input(context, x, y, (origin_x, origin_y), orientation, tolerance)
    });
    match result {
        Some(Some(event)) => {
            let (_, payload) = event_payload(&event);
            dispatch_events(id, vec![event]);
            Ok(json_to_js(&payload))
        }
        Some(None) => Ok(JsValue::NULL),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Hit test the legend laid out at `(origin_x, origin_y)` with the same orientation as
/// `legend_layout`. Returns `{ index, series, hidden }` or `null`.
#[wasm_bindgen]
pub fn legend_hit(
    id: u32,
    x: f64,
    y: f64,
    origin_x: f64,
    origin_y: f64,
    horizontal: bool,
    tolerance: f64,
) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        let orientation = if horizontal {
            LegendOrientation::Horizontal
        } else {
            LegendOrientation::Vertical
        };
        Ok(
            match context.scene.hit_test_legend(
                x,
                y,
                &context.doc.style,
                (origin_x, origin_y),
                orientation,
                tolerance,
            ) {
                Some(hit) => serde_json::json!({
                    "index": hit.index,
                    "series": hit.series,
                    "hidden": hit.hidden,
                }),
                None => serde_json::Value::Null,
            },
        )
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Lay out the tooltip declared by `interaction.tooltip` for a visible row around the pointer
/// anchor `(x, y)` in view pixels. Returns `null` when no tooltip is declared or the row is not
/// visible.
#[wasm_bindgen]
pub fn tooltip(id: u32, row_id: &str, x: f64, y: f64) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        let layout = fof_tooltip_layout(&context.scene, &context.doc.style, row_id, (x, y));
        Ok(match layout {
            Some(layout) => serde_json::json!({
                "title": layout.title.map(|entry| serde_json::json!({
                    "field": entry.field,
                    "value": entry.value,
                })),
                "entries": layout
                    .entries
                    .into_iter()
                    .map(|entry| serde_json::json!({
                        "field": entry.field,
                        "value": entry.value,
                    }))
                    .collect::<Vec<_>>(),
                "anchor": [layout.anchor.0, layout.anchor.1],
                "x": layout.x,
                "y": layout.y,
                "width": layout.width,
                "height": layout.height,
                "side": match layout.side {
                    TooltipSide::Right => "right",
                    TooltipSide::Left => "left",
                },
                "row_id": layout.row_id,
                "fields": layout
                    .row_fields
                    .into_iter()
                    .map(|entry| serde_json::json!({
                        "field": entry.field,
                        "value": entry.value,
                    }))
                    .collect::<Vec<_>>(),
                "guide": layout.guide,
                "comparison": layout.comparison,
            }),
            None => serde_json::Value::Null,
        })
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableModelRequest {
    data: Data,
    #[serde(default)]
    shared_filter: Option<fof::Predicate>,
    #[serde(default)]
    view: TableViewState,
    #[serde(default)]
    selection: Vec<String>,
    #[serde(default)]
    hover: Option<String>,
    #[serde(default)]
    focus: Option<String>,
}

/// Build a v2 table model from a request object
/// `{ data, shared_filter?, view?, selection?, hover?, focus? }`.
#[wasm_bindgen]
pub fn table_model(request: JsValue) -> Result<JsValue, JsValue> {
    let request: TableModelRequest = from_js(&request, "request").map_err(err)?;
    let model = build_table_model(
        &request.data,
        request.shared_filter.as_ref(),
        &request.view,
        &request.selection,
        request.hover.as_deref(),
        request.focus.as_deref(),
    );
    Ok(json_to_js(&serde_json::json!(model)))
}

/// Run one v2 workspace action (`WorkspaceState` + `WorkspaceAction` JSON/JS values) and
/// return `{ state, effects }`.
#[wasm_bindgen]
pub fn workspace_reduce(state: JsValue, action: JsValue) -> Result<JsValue, JsValue> {
    let state: WorkspaceState = from_js(&state, "state").map_err(err)?;
    let action: WorkspaceAction = from_js(&action, "action").map_err(err)?;
    match state.reduce(action) {
        Ok(update) => Ok(json_to_js(&serde_json::json!(update))),
        Err(error) => Err(err(error.to_string())),
    }
}

/// Build the table model for a full `WorkspaceState` JSON/JS value (shared filter, table-local
/// view state and selection/hover/focus already live on the state).
#[wasm_bindgen]
pub fn workspace_table_model(state: JsValue) -> Result<JsValue, JsValue> {
    let state: WorkspaceState = from_js(&state, "state").map_err(err)?;
    Ok(json_to_js(&serde_json::json!(state.table_model())))
}

/// Build table-side control descriptors from a workspace state JSON/JS value.
#[wasm_bindgen]
pub fn workspace_table_controls(state: JsValue) -> Result<JsValue, JsValue> {
    let state: WorkspaceState = from_js(&state, "state").map_err(err)?;
    Ok(json_to_js(&serde_json::json!(state.table_controls())))
}

/// Build a bound chart view `{ spec, reader }` from `(state, base_spec, base_reader)` JSON/JS
/// values, applying the workspace data, shared filter, selection/hover/focus and presentation.
#[wasm_bindgen]
pub fn workspace_chart_view(
    state: JsValue,
    spec: JsValue,
    reader: JsValue,
) -> Result<JsValue, JsValue> {
    let state: WorkspaceState = from_js(&state, "state").map_err(err)?;
    let spec: Spec = from_js(&spec, "spec").map_err(err)?;
    let reader: ReaderState = from_js(&reader, "reader").map_err(err)?;
    Ok(json_to_js(&serde_json::json!(
        state.chart_view(&spec, &reader)
    )))
}

/// Build chart-embedded control descriptors from `(state, base_spec, base_reader)` JSON/JS
/// values: `{ coordinate, mark, stack, lightness, chroma, categories, legend }`.
#[wasm_bindgen]
pub fn workspace_controls(
    state: JsValue,
    spec: JsValue,
    reader: JsValue,
) -> Result<JsValue, JsValue> {
    let state: WorkspaceState = from_js(&state, "state").map_err(err)?;
    let spec: Spec = from_js(&spec, "spec").map_err(err)?;
    let reader: ReaderState = from_js(&reader, "reader").map_err(err)?;
    let controls = state
        .controls(&spec, &reader)
        .map_err(|error| err(error.to_string()))?;
    Ok(json_to_js(&serde_json::json!(controls)))
}

/// Build chart-embedded control descriptors directly from `(spec, reader, style)` JSON/JS
/// values using the style's colour scheme.
#[wasm_bindgen]
pub fn chart_controls(spec: JsValue, reader: JsValue, style: JsValue) -> Result<JsValue, JsValue> {
    let spec: Spec = from_js(&spec, "spec").map_err(err)?;
    let reader: ReaderState = from_js(&reader, "reader").map_err(err)?;
    let style: Style = from_js(&style, "style").map_err(err)?;
    let scheme = style.color_scheme.clone();
    let controls = fof::ChartControls::for_spec(&spec, &reader, &scheme)
        .map_err(|error| err(error.to_string()))?;
    Ok(json_to_js(&serde_json::json!(controls)))
}

/// Read chart-embedded control descriptors for context `id` from its current document state.
#[wasm_bindgen]
pub fn context_controls(id: u32) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> Result<serde_json::Value, String> {
        let mut spec = context.doc.spec.clone();
        spec.data = context.doc.data.clone();
        let scheme = context.doc.style.color_scheme.clone();
        let controls = fof::ChartControls::for_spec(&spec, &context.doc.state, &scheme)
            .map_err(|error| error.to_string())?;
        Ok(serde_json::json!(controls))
    });
    match result {
        Some(Ok(value)) => Ok(json_to_js(&value)),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

fn mutate_document(id: u32, mutate: impl FnOnce(&mut Document)) -> Result<(), JsValue> {
    let result = with_context(id, move |context| -> Result<(), String> {
        let mut next = context.doc.clone();
        mutate(&mut next);
        let scene = build(&next)?;
        context.doc = next;
        context.scene = scene;
        context.transition = None;
        clear_error(context);
        size_canvas(&context.canvas, context.doc.width, context.doc.height);
        paint_context(context);
        Ok(())
    });
    match result {
        Some(Ok(())) => Ok(()),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

fn mutate_reader_state(id: u32, mutate: impl FnOnce(&mut ReaderState)) -> Result<(), JsValue> {
    mutate_document(id, move |doc| mutate(&mut doc.state))
}

/// Change the context's reader coordinate choice (`null` clears it) and repaint.
#[wasm_bindgen]
pub fn set_coordinate(id: u32, coordinate: JsValue) -> Result<(), JsValue> {
    let coordinate: Option<fof::Coordinate> = from_js(&coordinate, "coordinate").map_err(err)?;
    mutate_reader_state(id, move |state| state.coordinate = coordinate)
}

/// Change the context's reader mark choice (`null` clears it) and repaint.
#[wasm_bindgen]
pub fn set_mark(id: u32, mark: JsValue) -> Result<(), JsValue> {
    let mark: Option<fof::Mark> = from_js(&mark, "mark").map_err(err)?;
    mutate_reader_state(id, move |state| state.mark = mark)
}

/// Change the context's reader stack choice (`null` clears it) and repaint.
#[wasm_bindgen]
pub fn set_stack(id: u32, stack: JsValue) -> Result<(), JsValue> {
    let stack: Option<fof::StackMode> = from_js(&stack, "stack").map_err(err)?;
    mutate_reader_state(id, move |state| state.stack = stack)
}

/// Change the context's reader fill toggle (`null` returns to the mark default) and repaint.
#[wasm_bindgen]
pub fn set_fill(id: u32, fill: JsValue) -> Result<(), JsValue> {
    let fill: Option<bool> = from_js(&fill, "fill").map_err(err)?;
    mutate_reader_state(id, move |state| state.fill = fill)
}

/// Change the context's reader stroke toggle (`null` returns to the mark default) and repaint.
#[wasm_bindgen]
pub fn set_stroke(id: u32, stroke: JsValue) -> Result<(), JsValue> {
    let stroke: Option<bool> = from_js(&stroke, "stroke").map_err(err)?;
    mutate_reader_state(id, move |state| state.stroke = stroke)
}

/// Pin or clear one category colour override on the context's shared colour scheme and repaint.
#[wasm_bindgen]
pub fn set_category_color(id: u32, category: String, color: JsValue) -> Result<(), JsValue> {
    let color: Option<fof::Color> = from_js(&color, "color").map_err(err)?;
    mutate_document(id, move |doc| {
        let scheme = &mut doc.style.color_scheme;
        match color {
            Some(color) => scheme.set_category_override(category, color),
            None => {
                scheme.clear_category_override(&category);
            }
        }
    })
}

/// Toggle one series label in the context's reader hidden-series set and repaint.
#[wasm_bindgen]
pub fn toggle_series(id: u32, series: String) -> Result<(), JsValue> {
    mutate_reader_state(id, move |state| {
        if let Some(index) = state
            .hidden_series
            .iter()
            .position(|existing| existing == &series)
        {
            state.hidden_series.remove(index);
        } else {
            state.hidden_series.push(series);
        }
    })
}

/// Return anchored overlay slots for all scene marks of context `id`.
#[wasm_bindgen]
pub fn overlay_slots(id: u32) -> Result<JsValue, JsValue> {
    let result = with_context(id, |context| -> serde_json::Value {
        serde_json::json!(fof::mark_overlay_slots(&context.scene))
    });
    match result {
        Some(value) => Ok(json_to_js(&value)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Derive a linkage slot from the context's current selection for a field name or array of field
/// names. Returns `{ fields, tuples }` or `null` when nothing is selected.
#[wasm_bindgen]
pub fn link_slot(id: u32, fields: JsValue) -> Result<JsValue, JsValue> {
    let fields = fields_from_js(&fields).map_err(err)?;
    let result = with_context(id, |context| -> Result<Option<serde_json::Value>, String> {
        let slot = link_slot_from_selection(&context.scene, &context.doc.state, &fields)
            .map_err(scene_error_text)?;
        Ok(slot.as_ref().map(slot_json))
    });
    match result {
        Some(Ok(Some(value))) => Ok(json_to_js(&value)),
        Some(Ok(None)) => Ok(JsValue::NULL),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Derive a linkage slot as persistent JSON text `{ "fields": [...], "tuples": [[...]] }`, or
/// `null` when nothing is selected. The text can be stored or sent and passed back to
/// `link_rows` / `apply_link`.
#[wasm_bindgen]
pub fn link_slot_text(id: u32, fields: JsValue) -> Result<JsValue, JsValue> {
    let fields = fields_from_js(&fields).map_err(err)?;
    let result = with_context(id, |context| -> Result<Option<String>, String> {
        let slot = link_slot_from_selection(&context.scene, &context.doc.state, &fields)
            .map_err(scene_error_text)?;
        match slot {
            Some(slot) => link_slot_to_json(&slot)
                .map(Some)
                .map_err(|error| error.to_string()),
            None => Ok(None),
        }
    });
    match result {
        Some(Ok(Some(text))) => Ok(JsValue::from_str(&text)),
        Some(Ok(None)) => Ok(JsValue::NULL),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Parse persistent slot JSON text into the JS slot object `{ fields, tuples }`.
#[wasm_bindgen]
pub fn link_parse(text: &str) -> Result<JsValue, JsValue> {
    let slot = link_slot_from_json(text).map_err(|error| err(error.to_string()))?;
    Ok(json_to_js(&slot_json(&slot)))
}

/// Return the row ids of a context that match a linkage slot (`null` yields an empty array).
#[wasm_bindgen]
pub fn link_rows(id: u32, slot: JsValue) -> Result<JsValue, JsValue> {
    let slot = slot_from_js(&slot).map_err(err)?;
    let result = with_context(id, |context| -> Result<Vec<String>, String> {
        match &slot {
            Some(slot) => fof_linked_rows(&context.scene, slot).map_err(scene_error_text),
            None => Ok(Vec::new()),
        }
    });
    match result {
        Some(Ok(rows)) => Ok(json_to_js(&serde_json::json!(rows))),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// Apply a linkage slot to the context's reader state (`null` clears the linked selection).
/// Headless and atomic: no events are emitted and a failed rebuild leaves the previous state.
#[wasm_bindgen]
pub fn apply_link(id: u32, slot: JsValue) -> Result<(), JsValue> {
    let slot = slot_from_js(&slot).map_err(err)?;
    let result = with_context(id, |context| -> Result<(), String> {
        let next_state = state_with_link(&context.scene, &context.doc.state, slot.as_ref())
            .map_err(scene_error_text)?;
        let mut next_doc = context.doc.clone();
        next_doc.state = next_state;
        let scene = build(&next_doc)?;
        context.doc = next_doc;
        context.scene = scene;
        clear_error(context);
        paint_context(context);
        Ok(())
    });
    match result {
        Some(Ok(())) => Ok(()),
        Some(Err(message)) => Err(err(message)),
        None => Err(err(format!("fof: unknown context {id}"))),
    }
}

/// The host's ResizeObserver calls this in CSS pixels; the canvas backing store uses the
/// device pixel ratio and the scene is rebuilt at the new size.
#[wasm_bindgen]
pub fn resize(id: u32, width: f64, height: f64) {
    let _ = with_context(id, |context| {
        let width = if width.is_finite() && width > 0.0 {
            width
        } else {
            f64::from(context.host.client_width())
        };
        let height = if height.is_finite() && height > 0.0 {
            height
        } else {
            f64::from(context.host.client_height())
        };
        context.doc.width = width.max(1.0);
        context.doc.height = height.max(1.0);
        context.transition = None;
        size_canvas(&context.canvas, context.doc.width, context.doc.height);
        match build(&context.doc) {
            Ok(scene) => {
                context.scene = scene;
                clear_error(context);
                paint_context(context);
            }
            Err(message) => report_error(context, &message),
        }
    });
}

#[wasm_bindgen]
pub fn unmount(id: u32) {
    CONTEXTS.with(|contexts| {
        contexts.borrow_mut().remove(&id);
    });
}

/// Decode a framed acc spec payload (`fof::encode_spec`) into the JSON-shaped spec value.
#[wasm_bindgen]
pub fn decode_spec_acc(bytes: &[u8]) -> Result<JsValue, JsValue> {
    let spec = fof::decode_spec(bytes).map_err(|error| err(format!("fof: spec acc: {error}")))?;
    let value =
        serde_json::to_value(&spec).map_err(|error| err(format!("fof: spec json: {error}")))?;
    Ok(json_to_js(&value))
}

/// Decode a framed acc data payload (`fof::encode_data`) into the JSON-shaped data value.
#[wasm_bindgen]
pub fn decode_data_acc(bytes: &[u8]) -> Result<JsValue, JsValue> {
    let data = fof::decode_data(bytes).map_err(|error| err(format!("fof: data acc: {error}")))?;
    let value =
        serde_json::to_value(&data).map_err(|error| err(format!("fof: data json: {error}")))?;
    Ok(json_to_js(&value))
}

/// Decode a framed acc reader-state payload (`fof::encode_state`) into its JSON-shaped value.
#[wasm_bindgen]
pub fn decode_state_acc(bytes: &[u8]) -> Result<JsValue, JsValue> {
    let state =
        fof::decode_state(bytes).map_err(|error| err(format!("fof: state acc: {error}")))?;
    let value =
        serde_json::to_value(&state).map_err(|error| err(format!("fof: state json: {error}")))?;
    Ok(json_to_js(&value))
}

/// Decode a framed acc row-delta payload (`fof::encode_delta`) into its JSON-shaped value.
#[wasm_bindgen]
pub fn decode_delta_acc(bytes: &[u8]) -> Result<JsValue, JsValue> {
    let delta =
        fof::decode_delta(bytes).map_err(|error| err(format!("fof: delta acc: {error}")))?;
    let value =
        serde_json::to_value(&delta).map_err(|error| err(format!("fof: delta json: {error}")))?;
    Ok(json_to_js(&value))
}
