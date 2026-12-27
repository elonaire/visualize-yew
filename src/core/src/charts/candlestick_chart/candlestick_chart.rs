use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement, MouseEvent, ResizeObserver,
    WheelEvent, window,
};
use yew::prelude::*;

// ============================================================================
// Config
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct CandlestickChartConfig {
    pub bullish_color: String,
    pub bearish_color: String,
    pub wick_color: String,
    pub show_grid: bool,
}

impl Default for CandlestickChartConfig {
    fn default() -> Self {
        Self {
            bullish_color: "#16a34a".into(),
            bearish_color: "#e11d48".into(),
            wick_color: "#6b7280".into(),
            show_grid: true,
        }
    }
}

// ============================================================================
// Data
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct Candle {
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub label: String,
}

impl Candle {
    pub fn new(label: &str, open: f64, high: f64, low: f64, close: f64) -> Self {
        Self {
            open,
            high,
            low,
            close,
            label: label.into(),
        }
    }
}

// ============================================================================
// Props
// ============================================================================

#[derive(Clone, PartialEq, Properties)]
pub struct CandlestickChartProps {
    pub data: Vec<Candle>,
    #[prop_or_default]
    pub config: CandlestickChartConfig,
}

// ============================================================================
// Layout (private; tests reach via `super::*`)
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
struct CandlePos {
    x: f64,
    y: f64, // top of wick = to_y(high)
    width: f64,
    height: f64,      // wick span = to_y(low) - to_y(high)
    body_top: f64,    // to_y(open.max(close))
    body_bottom: f64, // to_y(open.min(close))
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    label: String,
    is_bullish: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct GridLine {
    y: f64,
    value: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct CandleChartLayout {
    candle_positions: Vec<CandlePos>,
    grid_lines: Vec<GridLine>,
    left_padding: f64,
    axis_padding: f64,
    slot_width: f64,
    min_value: f64,
    max_value: f64,
}

fn get_context(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas
        .get_context("2d")
        .ok()??
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()
}

/// Format a float with exactly two decimal places and comma-grouped integer
/// part. Mirrors Leptos's `format_with_commas(value, Some(2))`.
///
/// Local helper — add `format_with_commas(f64, Option<usize>)` to
/// `utils::number_format` and replace this when convenient.
fn format_price(v: f64) -> String {
    let formatted = format!("{:.2}", v);
    let (int_part, frac_part) = formatted
        .split_once('.')
        .map(|(i, f)| (i, f.to_string()))
        .unwrap_or((&formatted, "00".to_string()));

    let negative = int_part.starts_with('-');
    let digits = if negative { &int_part[1..] } else { int_part };

    let mut with_commas = String::new();
    for (i, c) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            with_commas.push(',');
        }
        with_commas.push(c);
    }
    let int_rev: String = with_commas.chars().rev().collect();

    let sign = if negative { "-" } else { "" };
    format!("{}{}.{}", sign, int_rev, frac_part)
}

fn canvas_dimensions(canvas: &HtmlCanvasElement) -> Option<(f64, f64)> {
    let parent = canvas.parent_element()?;
    let width = parent.client_width() as f64;
    let height = width * 0.6;
    if width < 1.0 || height < 1.0 {
        return None;
    }
    Some((width, height))
}

fn compute_paddings(width: f64, height: f64) -> (f64, f64) {
    let axis_padding = (height * 0.12).clamp(28.0, 60.0);
    let left_padding = (width * 0.1).clamp(40.0, 60.0);
    (left_padding, axis_padding)
}

fn compute_candle_layout(width: f64, height: f64, data: &[Candle]) -> Option<CandleChartLayout> {
    if data.is_empty() || width <= 0.0 || height <= 0.0 {
        return None;
    }

    let (left_padding, axis_padding) = compute_paddings(width, height);

    let candle_margin = 0.2;

    let max_value = data
        .iter()
        .map(|c| c.high)
        .fold(f64::NEG_INFINITY, f64::max)
        * 1.05;
    let min_value = data.iter().map(|c| c.low).fold(f64::INFINITY, f64::min) * 0.95;
    let value_range = max_value - min_value;

    if value_range == 0.0 {
        return None;
    }

    let chart_width = width - left_padding - axis_padding;
    let chart_height = height - axis_padding * 2.0;
    let slot_width = chart_width / data.len() as f64;
    let candle_width = (slot_width * (1.0 - candle_margin)).max(0.5);

    let to_y = |value: f64| -> f64 {
        height - axis_padding - ((value - min_value) / value_range) * chart_height
    };

    let num_grid_lines = 5;
    let step_value = (max_value - min_value) / num_grid_lines as f64;
    let step_height = chart_height / num_grid_lines as f64;

    let grid_lines = (0..=num_grid_lines)
        .map(|i| GridLine {
            y: height - axis_padding - i as f64 * step_height,
            value: min_value + i as f64 * step_value,
        })
        .collect();

    let candle_positions = data
        .iter()
        .enumerate()
        .map(|(i, candle)| {
            let slot_x = left_padding + i as f64 * slot_width;
            let candle_x = slot_x + (slot_width - candle_width) / 2.0;
            CandlePos {
                x: candle_x,
                y: to_y(candle.high),
                width: candle_width,
                height: to_y(candle.low) - to_y(candle.high),
                body_top: to_y(candle.open.max(candle.close)),
                body_bottom: to_y(candle.open.min(candle.close)),
                open: candle.open,
                high: candle.high,
                low: candle.low,
                close: candle.close,
                label: candle.label.clone(),
                is_bullish: candle.close >= candle.open,
            }
        })
        .collect();

    Some(CandleChartLayout {
        candle_positions,
        grid_lines,
        left_padding,
        axis_padding,
        slot_width,
        min_value,
        max_value,
    })
}

fn draw_candlestick_chart(
    context: &CanvasRenderingContext2d,
    width: f64,
    height: f64,
    data: &[Candle],
    config: &CandlestickChartConfig,
) -> Vec<CandlePos> {
    let Some(layout) = compute_candle_layout(width, height, data) else {
        return vec![];
    };

    let y_label_font_size = (height * 0.045).clamp(9.0, 12.0);
    let x_label_font_size = (height * 0.04).clamp(8.0, 11.0);

    context.clear_rect(0.0, 0.0, width, height);

    context.set_line_width(1.0);
    context.set_fill_style_str("black");
    context.set_text_align("right");
    context.set_text_baseline("middle");
    context.set_font(&format!("{}px Arial", y_label_font_size));

    for line in &layout.grid_lines {
        if config.show_grid {
            context.set_stroke_style_str("#e5e7eb");
            context.begin_path();
            context.move_to(layout.left_padding, line.y);
            context.line_to(width - layout.axis_padding, line.y);
            context.stroke();
        }

        let _ = context.fill_text(
            &format!("{:.2}", line.value),
            layout.left_padding - 8.0,
            line.y,
        );
    }

    context.set_stroke_style_str("#e5e7eb");
    context.begin_path();
    context.move_to(layout.left_padding, height - layout.axis_padding);
    context.line_to(width - layout.axis_padding, height - layout.axis_padding);
    context.stroke();

    for pos in &layout.candle_positions {
        let color = if pos.is_bullish {
            config.bullish_color.as_str()
        } else {
            config.bearish_color.as_str()
        };
        let wick_x = pos.x + pos.width / 2.0;
        let body_height = (pos.body_bottom - pos.body_top).max(1.0);

        context.set_stroke_style_str(config.wick_color.as_str());
        context.set_line_width(1.0_f64.min(pos.width));
        context.begin_path();
        context.move_to(wick_x, pos.y);
        context.line_to(wick_x, pos.body_top);
        context.stroke();

        context.begin_path();
        context.move_to(wick_x, pos.body_bottom);
        context.line_to(wick_x, pos.y + pos.height);
        context.stroke();

        if pos.width < 2.0 {
            context.set_stroke_style_str(color);
            context.set_line_width(pos.width);
            context.begin_path();
            context.move_to(wick_x, pos.body_top);
            context.line_to(wick_x, pos.body_bottom);
            context.stroke();
        } else {
            context.set_fill_style_str(color);
            context.fill_rect(pos.x, pos.body_top, pos.width, body_height);
            context.set_stroke_style_str(color);
            context.set_line_width(1.0);
            context.stroke_rect(pos.x, pos.body_top, pos.width, body_height);
        }

        if layout.slot_width > 30.0 {
            context.set_fill_style_str("black");
            context.set_text_align("right");
            context.set_text_baseline("middle");
            context.set_font(&format!("{}px Arial", x_label_font_size));
            context.save();
            let _ = context.translate(wick_x, height - layout.axis_padding / 2.0);
            let _ = context.rotate(-std::f64::consts::PI / 4.0);
            let _ = context.fill_text(&pos.label, 0.0, 0.0);
            context.restore();
        }
    }

    layout.candle_positions
}

fn find_candle_at(positions: &[CandlePos], x: f64) -> Option<(usize, &CandlePos)> {
    positions
        .iter()
        .enumerate()
        .find(|(_, c)| x >= c.x && x <= c.x + c.width)
}

fn tooltip_left(x: f64, tooltip_width: f64, canvas_width: f64, gap: f64) -> f64 {
    if x + gap + tooltip_width > canvas_width {
        (x - gap - tooltip_width).max(0.0)
    } else {
        x + gap
    }
}

fn compute_zoom(
    x: f64,
    canvas_width: f64,
    canvas_height: f64,
    total: usize,
    start: usize,
    end: usize,
    delta_sign: isize,
) -> (usize, usize) {
    let (left_padding, right_padding) = compute_paddings(canvas_width, canvas_height);
    let chart_width = canvas_width - left_padding - right_padding;
    let visible = end.saturating_sub(start);

    let mouse_ratio = ((x - left_padding) / chart_width).clamp(0.0, 1.0);
    let center = start + (mouse_ratio * visible as f64) as usize;

    let new_visible = ((visible as isize + delta_sign).max(2) as usize).min(total);

    let new_start = center.saturating_sub((mouse_ratio * new_visible as f64) as usize);
    let new_end = (new_start + new_visible).min(total);
    let new_start = new_end.saturating_sub(new_visible);

    (new_start, new_end)
}

fn compute_pan(
    drag_start_x: f64,
    current_x: f64,
    canvas_width: f64,
    canvas_height: f64,
    total: usize,
    drag_start: usize,
    drag_end: usize,
) -> (usize, usize) {
    let visible = drag_end.saturating_sub(drag_start);
    let (left_padding, right_padding) = compute_paddings(canvas_width, canvas_height);
    let chart_width = canvas_width - left_padding - right_padding;
    if visible == 0 || chart_width <= 0.0 {
        return (drag_start, drag_end);
    }

    let candle_width = chart_width / visible as f64;
    let delta_candles = ((drag_start_x - current_x) / candle_width).round() as isize;
    let max_start = total.saturating_sub(visible);
    let new_start = (drag_start as isize + delta_candles).clamp(0, max_start as isize) as usize;
    let new_end = new_start + visible;

    (new_start, new_end)
}

// ============================================================================
// Component
// ============================================================================

#[function_component]
pub fn CandlestickChart(props: &CandlestickChartProps) -> Html {
    let canvas_ref = use_node_ref();
    let tooltip_ref = use_node_ref();
    let crosshair_ref = use_node_ref();

    // ---- Reactive state (changes trigger re-render) -----------------------
    let view_start = use_state(|| 0usize);
    let view_end = use_state(|| props.data.len());
    let pinned = use_state(|| true);
    let dimensions = use_state(|| (0.0_f64, 0.0_f64));

    // ---- Non-reactive operational state (use_mut_ref: no re-render) ------
    let is_dragging = use_mut_ref(|| false);
    let drag_start_x = use_mut_ref(|| 0.0_f64);
    let drag_start_view = use_mut_ref(|| (0usize, 0usize));
    let hovered_index = use_mut_ref(|| None::<usize>);
    let mouse_x = use_mut_ref(|| 0.0_f64);
    let candle_positions = use_mut_ref(|| Vec::<CandlePos>::new());

    // ---- Effect 1: ResizeObserver ----------------------------------------
    {
        let canvas_ref = canvas_ref.clone();
        let dimensions = dimensions.clone();
        use_effect_with((), move |_| {
            let empty_cleanup: Box<dyn FnOnce()> = Box::new(|| ());

            let Some(canvas) = canvas_ref.cast::<HtmlCanvasElement>() else {
                return empty_cleanup;
            };
            let Some(parent) = canvas.parent_element() else {
                return empty_cleanup;
            };

            let dims_cb = dimensions.clone();
            let canvas_ref_cb = canvas_ref.clone();
            let closure = Closure::<dyn FnMut()>::new(move || {
                if let Some(canvas) = canvas_ref_cb.cast::<HtmlCanvasElement>() {
                    if let Some(parent) = canvas.parent_element() {
                        let w = parent.client_width() as f64;
                        dims_cb.set((w, w * 0.6));
                    }
                }
            });

            let cb_fn: &js_sys::Function = closure.as_ref().unchecked_ref();
            let Ok(observer) = ResizeObserver::new(cb_fn) else {
                return empty_cleanup;
            };
            observer.observe(&parent);

            let w = parent.client_width() as f64;
            dimensions.set((w, w * 0.6));

            Box::new(move || {
                observer.disconnect();
                drop(closure);
            })
        });
    }

    // ---- Effect 2: Auto-scroll when data length changes -------------------
    // Only `data_len` is a dependency — matches Leptos behavior where
    // `pinned` and `view_start/end` are read untracked.
    let data_len = props.data.len();
    let pinned_val = *pinned;
    let view_start_val = *view_start;
    let view_end_val = *view_end;
    {
        let view_start = view_start.clone();
        let view_end = view_end.clone();
        use_effect_with(data_len, move |data_len| {
            if pinned_val {
                let total = *data_len;
                let visible = view_end_val.saturating_sub(view_start_val);
                let new_end = total;
                let new_start = new_end.saturating_sub(visible);
                view_start.set(new_start);
                view_end.set(new_end);
            }
        });
    }

    // ---- Effect 3: Redraw on any relevant change --------------------------
    let data_val = props.data.clone();
    let config_val = props.config.clone();
    let width = dimensions.0;
    let height = dimensions.1;
    {
        let canvas_ref = canvas_ref.clone();
        let tooltip_ref = tooltip_ref.clone();
        let crosshair_ref = crosshair_ref.clone();
        let candle_positions = candle_positions.clone();
        let hovered_index = hovered_index.clone();
        let mouse_x = mouse_x.clone();

        use_effect_with(
            (
                data_val,
                config_val,
                view_start_val,
                view_end_val,
                width,
                height,
            ),
            move |(data, config, view_start_v, view_end_v, width_v, height_v)| {
                let Some(canvas) = canvas_ref.cast::<HtmlCanvasElement>() else {
                    return;
                };
                let Some(context) = get_context(&canvas) else {
                    return;
                };
                let Some(win) = window() else {
                    return;
                };

                if *width_v < 1.0 || *height_v < 1.0 {
                    return;
                }

                let dpr = win.device_pixel_ratio();
                canvas.set_width((*width_v * dpr) as u32);
                canvas.set_height((*height_v * dpr) as u32);

                if context.reset_transform().is_err() {
                    return;
                }
                if context.scale(dpr, dpr).is_err() {
                    return;
                }

                let total = data.len();
                let start = (*view_start_v).min(total.saturating_sub(1));
                let end = (*view_end_v).min(total);
                let (start, end) = if start >= end {
                    (end.saturating_sub(1), end)
                } else {
                    (start, end)
                };

                let data_slice = &data[start..end];
                let candles =
                    draw_candlestick_chart(&context, *width_v, *height_v, data_slice, config);
                *candle_positions.borrow_mut() = candles.clone();

                // Keep tooltip & crosshair in sync with fresh data while hovering
                let hovered_opt = *hovered_index.borrow();
                if let Some(idx) = hovered_opt {
                    if let Some(candle) = candles.get(idx) {
                        if let Some(tooltip) = tooltip_ref.cast::<HtmlElement>() {
                            tooltip.set_inner_html(&format!(
                                "<strong>{}</strong><br/>O: {:.2}  H: {:.2}  L: {:.2}  C: {:.2}",
                                candle.label, candle.open, candle.high, candle.low, candle.close,
                            ));

                            let canvas_width = canvas.client_width() as f64;
                            let tooltip_width = tooltip.offset_width() as f64;
                            let cursor_x = *mouse_x.borrow();
                            let left = tooltip_left(cursor_x, tooltip_width, canvas_width, 10.0);
                            let _ = tooltip.style().set_property("left", &format!("{}px", left));
                        }
                        if let Some(crosshair) = crosshair_ref.cast::<HtmlElement>() {
                            let crosshair_x = candle.x + candle.width / 2.0;
                            let _ = crosshair
                                .style()
                                .set_property("left", &format!("{}px", crosshair_x));
                        }
                    } else {
                        *hovered_index.borrow_mut() = None;
                    }
                }
            },
        );
    }

    // ---- Wheel: zoom ------------------------------------------------------
    let onwheel = {
        let canvas_ref = canvas_ref.clone();
        let view_start = view_start.clone();
        let view_end = view_end.clone();
        let pinned = pinned.clone();
        let data_len = props.data.len();
        Callback::from(move |e: WheelEvent| {
            let Some(canvas) = canvas_ref.cast::<HtmlCanvasElement>() else {
                return;
            };
            let rect = canvas.get_bounding_client_rect();
            let x = e.client_x() as f64 - rect.left();

            let start = *view_start;
            let end = *view_end;
            let delta_sign = e.delta_y().signum() as isize;

            let Some((canvas_width, canvas_height)) = canvas_dimensions(&canvas) else {
                return;
            };
            let (new_start, new_end) = compute_zoom(
                x,
                canvas_width,
                canvas_height,
                data_len,
                start,
                end,
                delta_sign,
            );

            pinned.set(new_end >= data_len);
            view_start.set(new_start);
            view_end.set(new_end);
            e.prevent_default();
        })
    };

    // ---- Mousedown: start drag --------------------------------------------
    let onmousedown = {
        let canvas_ref = canvas_ref.clone();
        let is_dragging = is_dragging.clone();
        let drag_start_x = drag_start_x.clone();
        let drag_start_view = drag_start_view.clone();
        let view_start = view_start.clone();
        let view_end = view_end.clone();
        Callback::from(move |e: MouseEvent| {
            let Some(canvas) = canvas_ref.cast::<HtmlCanvasElement>() else {
                return;
            };
            let rect = canvas.get_bounding_client_rect();
            let x = e.client_x() as f64 - rect.left();

            *is_dragging.borrow_mut() = true;
            *drag_start_x.borrow_mut() = x;
            *drag_start_view.borrow_mut() = (*view_start, *view_end);
        })
    };

    // ---- Mousemove: pan (if dragging) + hover hit-test -------------------
    let onmousemove = {
        let canvas_ref = canvas_ref.clone();
        let tooltip_ref = tooltip_ref.clone();
        let crosshair_ref = crosshair_ref.clone();
        let is_dragging = is_dragging.clone();
        let drag_start_x = drag_start_x.clone();
        let drag_start_view = drag_start_view.clone();
        let hovered_index = hovered_index.clone();
        let mouse_x = mouse_x.clone();
        let candle_positions = candle_positions.clone();
        let view_start = view_start.clone();
        let view_end = view_end.clone();
        let pinned = pinned.clone();
        let data_len = props.data.len();
        Callback::from(move |e: MouseEvent| {
            let Some(canvas) = canvas_ref.cast::<HtmlCanvasElement>() else {
                return;
            };
            let Some(tooltip) = tooltip_ref.cast::<HtmlElement>() else {
                return;
            };
            let Some(crosshair) = crosshair_ref.cast::<HtmlElement>() else {
                return;
            };

            let rect = canvas.get_bounding_client_rect();
            let x = e.client_x() as f64 - rect.left();
            let y = e.client_y() as f64 - rect.top();

            // Pan if dragging
            let dragging = *is_dragging.borrow();
            if dragging {
                let (drag_start, drag_end) = *drag_start_view.borrow();
                let start_x = *drag_start_x.borrow();

                if let Some((width, height)) = canvas_dimensions(&canvas) {
                    let (new_start, new_end) =
                        compute_pan(start_x, x, width, height, data_len, drag_start, drag_end);
                    pinned.set(new_end >= data_len);
                    view_start.set(new_start);
                    view_end.set(new_end);
                }
            }

            // Hover
            let hovered = {
                let positions = candle_positions.borrow();
                find_candle_at(&positions, x).map(|(idx, c)| (idx, c.clone()))
            };

            let tooltip_style = tooltip.style();
            let crosshair_style = crosshair.style();

            if let Some((idx, candle)) = hovered {
                *hovered_index.borrow_mut() = Some(idx);
                *mouse_x.borrow_mut() = x;

                tooltip.set_inner_html(&format!(
                    "<strong>{}</strong><br/>O: {}  H: {}  L: {}  C: {}",
                    candle.label,
                    format_price(candle.open),
                    format_price(candle.high),
                    format_price(candle.low),
                    format_price(candle.close),
                ));
                let _ = tooltip_style.set_property("display", "block");

                let tooltip_width = tooltip.offset_width() as f64;
                let canvas_width = canvas.client_width() as f64;
                let left = tooltip_left(x, tooltip_width, canvas_width, 10.0);
                let _ = tooltip_style.set_property("left", &format!("{}px", left));
                let _ = tooltip_style.set_property("top", &format!("{}px", y - 28.0));

                let crosshair_x = candle.x + candle.width / 2.0;
                let _ = crosshair_style.set_property("display", "block");
                let _ = crosshair_style.set_property("left", &format!("{}px", crosshair_x));
                let _ = crosshair_style
                    .set_property("height", &format!("{}px", canvas.client_height()));
            } else {
                *hovered_index.borrow_mut() = None;
                let _ = tooltip_style.set_property("display", "none");
                let _ = crosshair_style.set_property("display", "none");
            }
        })
    };

    // ---- Mouseup: end drag ------------------------------------------------
    let onmouseup = {
        let is_dragging = is_dragging.clone();
        Callback::from(move |_: MouseEvent| {
            *is_dragging.borrow_mut() = false;
        })
    };

    // ---- Mouseleave: end drag + hide tooltip/crosshair --------------------
    let onmouseleave = {
        let is_dragging = is_dragging.clone();
        let hovered_index = hovered_index.clone();
        let tooltip_ref = tooltip_ref.clone();
        let crosshair_ref = crosshair_ref.clone();
        Callback::from(move |_: MouseEvent| {
            *is_dragging.borrow_mut() = false;
            *hovered_index.borrow_mut() = None;
            if let Some(tooltip) = tooltip_ref.cast::<HtmlElement>() {
                let _ = tooltip.style().set_property("display", "none");
            }
            if let Some(crosshair) = crosshair_ref.cast::<HtmlElement>() {
                let _ = crosshair.style().set_property("display", "none");
            }
        })
    };

    let visible_count = (*view_end).saturating_sub(*view_start);
    let total = props.data.len();
    let live_indicator = if *pinned { "● Live" } else { "○ Paused" };

    html! {
        <div style="width: 100%;">
            <div style="position: relative;">
                <canvas
                    ref={canvas_ref}
                    style="width: 100%; height: 100%; cursor: grab;"
                    onwheel={onwheel}
                    onmousedown={onmousedown}
                    onmousemove={onmousemove}
                    onmouseup={onmouseup}
                    onmouseleave={onmouseleave}
                />
                <div
                    ref={crosshair_ref}
                    style="
                        position: absolute;
                        top: 0;
                        display: none;
                        width: 0;
                        border-left: 1px dashed #9ca3af;
                        pointer-events: none;
                    "
                />
                <div
                    ref={tooltip_ref}
                    style="
                        position: absolute;
                        display: none;
                        background: rgba(0,0,0,0.75);
                        color: white;
                        padding: 4px 8px;
                        border-radius: 4px;
                        font-size: 13px;
                        pointer-events: none;
                        line-height: 1.6;
                        white-space: nowrap;
                    "
                />
            </div>
            <div style="display: flex; gap: 8px; margin-top: 6px; font-size: 12px; color: #6b7280;">
                <span>{"Scroll to zoom"}</span>
                <span>{"·"}</span>
                <span>{"Drag to pan"}</span>
                <span>{"·"}</span>
                {format!("Showing {} of {} candles", visible_count, total)}
                <span>{"·"}</span>
                {live_indicator}
            </div>
        </div>
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    // ---------- layout tests ----------

    #[wasm_bindgen_test]
    fn empty_data_produces_no_layout() {
        assert!(compute_candle_layout(800.0, 480.0, &[]).is_none());
    }

    #[wasm_bindgen_test]
    fn all_zero_candles_produce_no_layout() {
        let data = vec![Candle::new("Mon", 0.0, 0.0, 0.0, 0.0)];
        assert!(compute_candle_layout(800.0, 480.0, &data).is_none());
    }

    #[wasm_bindgen_test]
    fn layout_has_one_position_per_candle_and_preserves_ohlc_labels() {
        let data = vec![
            Candle::new("Mon", 100.0, 115.0, 95.0, 110.0),
            Candle::new("Tue", 110.0, 120.0, 105.0, 108.0),
            Candle::new("Wed", 108.0, 112.0, 100.0, 102.0),
        ];
        let layout = compute_candle_layout(800.0, 480.0, &data).unwrap();

        assert_eq!(layout.candle_positions.len(), 3);
        assert_eq!(layout.candle_positions[0].label, "Mon");
        assert_eq!(layout.candle_positions[1].label, "Tue");
        assert_eq!(layout.candle_positions[2].label, "Wed");

        assert_eq!(layout.candle_positions[0].open, 100.0);
        assert_eq!(layout.candle_positions[0].high, 115.0);
        assert_eq!(layout.candle_positions[0].low, 95.0);
        assert_eq!(layout.candle_positions[0].close, 110.0);
    }

    #[wasm_bindgen_test]
    fn candles_are_ordered_left_to_right_and_inside_plot_area() {
        let data = vec![
            Candle::new("Mon", 100.0, 115.0, 95.0, 110.0),
            Candle::new("Tue", 110.0, 120.0, 105.0, 108.0),
            Candle::new("Wed", 108.0, 112.0, 100.0, 102.0),
        ];
        let layout = compute_candle_layout(800.0, 480.0, &data).unwrap();

        let a = &layout.candle_positions[0];
        let b = &layout.candle_positions[1];
        let c = &layout.candle_positions[2];

        assert!(a.x < b.x);
        assert!(b.x < c.x);

        for pos in &layout.candle_positions {
            assert!(pos.x >= layout.left_padding);
            assert!(pos.y >= layout.axis_padding - 1e-9);
            assert!(pos.y + pos.height <= 480.0 - layout.axis_padding + 1e-9);
        }
    }

    #[wasm_bindgen_test]
    fn body_and_wick_extents_are_consistent() {
        let data = vec![Candle::new("Mon", 100.0, 120.0, 80.0, 110.0)];
        let layout = compute_candle_layout(800.0, 480.0, &data).unwrap();
        let pos = &layout.candle_positions[0];

        assert!(pos.y < pos.body_top);
        assert!(pos.y + pos.height > pos.body_bottom);
        assert!(pos.body_top < pos.body_bottom);
        assert!(pos.is_bullish);
    }

    #[wasm_bindgen_test]
    fn bearish_candle_when_close_below_open() {
        let data = vec![Candle::new("Mon", 110.0, 120.0, 90.0, 100.0)];
        let layout = compute_candle_layout(800.0, 480.0, &data).unwrap();
        assert!(!layout.candle_positions[0].is_bullish);
    }

    #[wasm_bindgen_test]
    fn grid_lines_span_the_plot_area() {
        let data = vec![
            Candle::new("Mon", 100.0, 115.0, 95.0, 110.0),
            Candle::new("Tue", 110.0, 120.0, 105.0, 108.0),
        ];
        let layout = compute_candle_layout(800.0, 480.0, &data).unwrap();

        assert_eq!(layout.grid_lines.len(), 6);
        assert!((layout.grid_lines[0].value - layout.min_value).abs() < 1e-9);
        assert!((layout.grid_lines.last().unwrap().value - layout.max_value).abs() < 1e-9);
        assert!(layout.grid_lines[0].y > layout.grid_lines.last().unwrap().y);
    }

    // ---------- interaction tests ----------

    #[wasm_bindgen_test]
    fn hit_testing_finds_the_correct_candle_by_x() {
        let data = vec![
            Candle::new("Mon", 100.0, 115.0, 95.0, 110.0),
            Candle::new("Tue", 110.0, 120.0, 105.0, 108.0),
            Candle::new("Wed", 108.0, 112.0, 100.0, 102.0),
        ];
        let layout = compute_candle_layout(800.0, 480.0, &data).unwrap();
        let positions = &layout.candle_positions;

        let first = &positions[0];
        let found = find_candle_at(positions, first.x + first.width / 2.0);
        assert_eq!(found.map(|(i, c)| (i, c.label.as_str())), Some((0, "Mon")));

        assert!(find_candle_at(positions, -1.0).is_none());
        assert!(find_candle_at(positions, 10_000.0).is_none());
    }

    #[wasm_bindgen_test]
    fn tooltip_flips_when_it_would_overflow() {
        assert_eq!(tooltip_left(100.0, 50.0, 500.0, 10.0), 110.0);
        assert_eq!(tooltip_left(470.0, 50.0, 500.0, 10.0), 410.0);
        assert_eq!(tooltip_left(10.0, 100.0, 50.0, 10.0), 0.0);
    }

    // ---------- padding consistency ----------

    #[wasm_bindgen_test]
    fn layout_paddings_match_compute_paddings() {
        let data = vec![Candle::new("Mon", 100.0, 115.0, 95.0, 110.0)];
        let layout = compute_candle_layout(800.0, 480.0, &data).unwrap();
        let (left, right) = compute_paddings(800.0, 480.0);
        assert_eq!(layout.left_padding, left);
        assert_eq!(layout.axis_padding, right);
    }

    #[wasm_bindgen_test]
    fn zoom_pivots_at_plot_edges() {
        let (left, right) = compute_paddings(800.0, 480.0);

        let (new_start, _) = compute_zoom(left, 800.0, 480.0, 100, 10, 60, -1);
        assert_eq!(new_start, 10);

        let plot_right_edge = 800.0 - right;
        let (_, new_end) = compute_zoom(plot_right_edge, 800.0, 480.0, 100, 10, 60, -1);
        assert_eq!(new_end, 60);
    }

    #[wasm_bindgen_test]
    fn zoom_in_reduces_visible_count() {
        let (start, end) = compute_zoom(400.0, 800.0, 480.0, 100, 10, 60, -1);
        assert_eq!(end - start, 49);
        assert!(start <= end);
        assert!(end <= 100);
    }

    #[wasm_bindgen_test]
    fn zoom_out_increases_visible_count() {
        let (start, end) = compute_zoom(400.0, 800.0, 480.0, 100, 10, 60, 1);
        assert_eq!(end - start, 51);
        assert!(end <= 100);
    }

    #[wasm_bindgen_test]
    fn zoom_respects_minimum_visible_count() {
        let (start, end) = compute_zoom(400.0, 800.0, 480.0, 100, 10, 12, -1);
        assert_eq!(end - start, 2);
    }

    #[wasm_bindgen_test]
    fn zoom_never_exceeds_total() {
        let (start, end) = compute_zoom(400.0, 800.0, 480.0, 20, 0, 20, 1);
        assert!(end <= 20);
        assert!(start <= end);
    }

    #[wasm_bindgen_test]
    fn pan_shifts_view_by_candle_width() {
        let (new_start, new_end) = compute_pan(300.0, 322.75, 800.0, 480.0, 100, 50, 80);
        assert_eq!(new_start, 49);
        assert_eq!(new_end, 79);
    }

    #[wasm_bindgen_test]
    fn pan_clamps_at_both_edges() {
        let (new_start, new_end) = compute_pan(2000.0, 0.0, 800.0, 480.0, 100, 10, 40);
        assert_eq!(new_start, 70);
        assert_eq!(new_end, 100);

        let (new_start, new_end) = compute_pan(0.0, 2000.0, 800.0, 480.0, 100, 10, 40);
        assert_eq!(new_start, 0);
        assert_eq!(new_end, 30);
    }

    // ---------- browser smoke test ----------

    fn mock_context() -> Option<CanvasRenderingContext2d> {
        let document = web_sys::window()?.document()?;
        let canvas = document
            .create_element("canvas")
            .ok()?
            .dyn_into::<HtmlCanvasElement>()
            .ok()?;
        get_context(&canvas)
    }

    #[wasm_bindgen_test]
    fn test_draw_candlestick_chart() {
        let Some(context) = mock_context() else {
            return;
        };

        let data = vec![
            Candle::new("Mon", 100.0, 115.0, 95.0, 110.0),
            Candle::new("Tue", 110.0, 120.0, 105.0, 108.0),
            Candle::new("Wed", 108.0, 112.0, 100.0, 102.0),
            Candle::new("Thu", 102.0, 118.0, 101.0, 115.0),
            Candle::new("Fri", 115.0, 125.0, 113.0, 120.0),
        ];
        let config = CandlestickChartConfig::default();

        let positions = draw_candlestick_chart(&context, 800.0, 480.0, &data, &config);

        assert_eq!(positions.len(), 5);
        assert_eq!(positions[0].label, "Mon");
        assert_eq!(positions[4].label, "Fri");
    }
}
