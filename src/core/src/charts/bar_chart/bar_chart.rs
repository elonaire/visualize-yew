use js_sys::Function;
use wasm_bindgen::{closure::Closure, JsCast};
use web_sys::{
    window, CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement, MouseEvent, ResizeObserver,
};
use yew::prelude::*;

use crate::utils::number_format::{format_int_with_commas, format_short_number, nice_ceiling};

// Config

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarChartConfig {
    pub bar_color: String,
    pub grid_color: String,
    pub axis_color: String,
}

impl Default for BarChartConfig {
    fn default() -> Self {
        Self {
            bar_color: "blue".into(),
            grid_color: "#cccccc".into(),
            axis_color: "black".into(),
        }
    }
}

impl BarChartConfig {
    pub fn new(bar_color: &str, grid_color: &str, axis_color: &str) -> Self {
        Self {
            bar_color: bar_color.into(),
            grid_color: grid_color.into(),
            axis_color: axis_color.into(),
        }
    }
}

// Data

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataPoint {
    pub name: String,
    pub value: i32,
}

impl DataPoint {
    pub fn new(name: &str, value: i32) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

// Props

#[derive(Clone, Properties, PartialEq, Debug, Eq)]
pub struct BarChartProps {
    pub data: Vec<DataPoint>,
    #[prop_or_default]
    pub config: BarChartConfig,
}

// Layout (pure, testable)

#[derive(Clone, Debug, PartialEq)]
struct BarRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    label: String,
    value: i32,
}

#[derive(Clone, Debug, PartialEq)]
struct GridLine {
    y: f64,
    value: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct XLabel {
    text: String,
    x: f64,
    y: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct ChartLayout {
    bar_rects: Vec<BarRect>,
    grid_lines: Vec<GridLine>,
    x_labels: Vec<XLabel>,
    left_padding: f64,
    axis_padding: f64,
    #[allow(dead_code)]
    max_value: f64,
}

fn compute_layout(width: f64, height: f64, data: &[DataPoint]) -> Option<ChartLayout> {
    if data.is_empty() || width <= 0.0 || height <= 0.0 {
        return None;
    }

    let axis_padding = (height * 0.12).clamp(28.0, 50.0);
    let left_padding = (width * 0.12).clamp(35.0, 50.0);

    let bar_padding = 0.3;
    let num_bars = data.len() as f64;
    let slot_width = (width - left_padding) / num_bars;
    let bar_width = slot_width * (1.0 - bar_padding);
    let bar_spacing = slot_width * bar_padding;

    let max_raw = data.iter().map(|p| p.value).max()?;
    let max_value = if max_raw <= 0 {
        1.0
    } else {
        nice_ceiling(max_raw as f64)
    };

    let available_height = height - axis_padding * 2.0;
    let num_grid_lines = 5;
    let step_value = max_value / num_grid_lines as f64;
    let step_height = available_height / num_grid_lines as f64;

    let grid_lines = (0..=num_grid_lines)
        .map(|i| GridLine {
            y: height - axis_padding - i as f64 * step_height,
            value: i as f64 * step_value,
        })
        .collect();

    let bar_rects = data
        .iter()
        .enumerate()
        .map(|(i, point)| {
            let x = left_padding + i as f64 * slot_width + bar_spacing / 2.0;
            let y = height - axis_padding - point.value as f64 * (available_height / max_value);
            let bar_height = height - axis_padding - y;
            BarRect {
                x,
                y,
                width: bar_width,
                height: bar_height,
                label: point.name.clone(),
                value: point.value,
            }
        })
        .collect();

    let x_labels = data
        .iter()
        .enumerate()
        .map(|(i, point)| XLabel {
            text: point.name.clone(),
            x: left_padding + i as f64 * slot_width + slot_width / 2.0,
            y: height - axis_padding / 2.0,
        })
        .collect();

    Some(ChartLayout {
        bar_rects,
        grid_lines,
        x_labels,
        left_padding,
        axis_padding,
        max_value,
    })
}

// Drawing

fn get_context(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas
        .get_context("2d")
        .ok()??
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()
}

fn draw_bar_chart(
    context: &CanvasRenderingContext2d,
    width: f64,
    height: f64,
    data: &[DataPoint],
    config: &BarChartConfig,
) -> Vec<BarRect> {
    let Some(layout) = compute_layout(width, height, data) else {
        context.clear_rect(0.0, 0.0, width, height);
        return vec![];
    };

    context.clear_rect(0.0, 0.0, width, height);

    // --- grid + y-axis labels ---
    context.set_stroke_style_str(&config.grid_color);
    context.set_line_width(1.0);
    context.set_fill_style_str(&config.axis_color);
    context.set_text_align("right");
    context.set_text_baseline("middle");
    context.set_font(&format!("{}px Arial", (height * 0.045).clamp(9.0, 12.0)));

    for line in &layout.grid_lines {
        context.begin_path();
        context.move_to(layout.left_padding, line.y);
        context.line_to(width, line.y);
        context.stroke();
        let _ = context.fill_text(
            &format_short_number(line.value),
            layout.left_padding - 10.0,
            line.y,
        );
    }

    // --- bars ---
    context.set_fill_style_str(&config.bar_color);
    for bar in &layout.bar_rects {
        context.fill_rect(bar.x, bar.y, bar.width, bar.height);
    }

    // --- x-axis labels (rotated −45°) ---
    context.set_fill_style_str(&config.axis_color);
    context.set_text_align("right");
    context.set_text_baseline("middle");
    context.set_font(&format!("{}px Arial", (height * 0.04).clamp(8.0, 11.0)));

    for label in &layout.x_labels {
        context.save();
        let _ = context.translate(label.x, label.y);
        let _ = context.rotate(-std::f64::consts::FRAC_PI_4);
        let _ = context.fill_text(&label.text, 0.0, 0.0);
        context.restore();
    }

    layout.bar_rects
}

fn find_bar_at(rects: &[BarRect], x: f64, y: f64) -> Option<&BarRect> {
    rects
        .iter()
        .find(|b| x >= b.x && x <= b.x + b.width && y >= b.y && y <= b.y + b.height)
}

fn tooltip_left(x: f64, tooltip_width: f64, canvas_width: f64, gap: f64) -> f64 {
    if x + gap + tooltip_width > canvas_width {
        (x - gap - tooltip_width).max(0.0)
    } else {
        x + gap
    }
}

// Component

#[function_component]
pub fn BarChart(props: &BarChartProps) -> Html {
    let canvas_ref = use_node_ref();
    let tooltip_ref = use_node_ref();
    let bar_rects = use_state(Vec::<BarRect>::new);
    let dimensions = use_state(|| (0.0_f64, 0.0_f64));

    // Effect 1: observe the canvas parent with ResizeObserver, keep
    // `dimensions` state up to date. Runs once on mount.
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

            // Callback for the observer: read parent width, set state.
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

            let cb_fn: &Function = closure.as_ref().unchecked_ref();
            let Ok(observer) = ResizeObserver::new(cb_fn) else {
                return empty_cleanup;
            };
            observer.observe(&parent);

            // Initial size — the observer only fires on *changes*.
            let w = parent.client_width() as f64;
            dimensions.set((w, w * 0.6));

            Box::new(move || {
                observer.disconnect();
                drop(closure);
            })
        });
    }

    // Effect 2: redraw whenever data, config, or dimensions change.
    {
        let canvas_ref = canvas_ref.clone();
        let bar_rects = bar_rects.clone();
        let data = props.data.clone();
        let config = props.config.clone();
        let (width, height) = *dimensions;

        use_effect_with(
            (data, config, width, height),
            move |(data, config, width, height)| {
                let Some(canvas) = canvas_ref.cast::<HtmlCanvasElement>() else {
                    return;
                };
                let Some(context) = get_context(&canvas) else {
                    return;
                };
                let Some(win) = window() else {
                    return;
                };

                if *width < 1.0 || *height < 1.0 {
                    return;
                }

                let dpr = win.device_pixel_ratio();
                canvas.set_width((*width * dpr) as u32);
                canvas.set_height((*height * dpr) as u32);

                // Guard against accumulated scale on re-renders.
                if context.reset_transform().is_err() {
                    return;
                }
                if context.scale(dpr, dpr).is_err() {
                    return;
                }

                let rects = draw_bar_chart(&context, *width, *height, data, config);
                bar_rects.set(rects);
            },
        );
    }

    // Hover: mousemove → hit-test against `bar_rects` → show tooltip.
    let onmousemove = {
        let canvas_ref = canvas_ref.clone();
        let tooltip_ref = tooltip_ref.clone();
        let bar_rects = bar_rects.clone();
        Callback::from(move |e: MouseEvent| {
            let Some(canvas) = canvas_ref.cast::<HtmlCanvasElement>() else {
                return;
            };
            let Some(tooltip) = tooltip_ref.cast::<HtmlElement>() else {
                return;
            };

            let rect = canvas.get_bounding_client_rect();
            let x = e.client_x() as f64 - rect.left();
            let y = e.client_y() as f64 - rect.top();

            let style = tooltip.style();

            if let Some(bar) = find_bar_at(&bar_rects, x, y) {
                tooltip.set_inner_text(&format!(
                    "{}: {}",
                    bar.label,
                    format_int_with_commas(bar.value as i64)
                ));
                let _ = style.set_property("display", "block");

                // Measure *after* setting content, so offset_width reflects it.
                let tooltip_width = tooltip.offset_width() as f64;
                let canvas_width = canvas.client_width() as f64;
                let left = tooltip_left(x, tooltip_width, canvas_width, 10.0);

                let _ = style.set_property("left", &format!("{}px", left));
                let _ = style.set_property("top", &format!("{}px", y - 28.0));
            } else {
                let _ = style.set_property("display", "none");
            }
        })
    };

    html! {
        <div style="width: 100%;">
            <div style="position: relative;">
                <canvas
                    ref={canvas_ref}
                    style="width: 100%; height: 100%; display: block;"
                    onmousemove={onmousemove}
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
                        white-space: nowrap;
                    "
                />
            </div>
        </div>
    }
}

// Tests

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    fn mock_context() -> Option<CanvasRenderingContext2d> {
        let document = web_sys::window()?.document()?;
        let canvas = document
            .create_element("canvas")
            .ok()?
            .dyn_into::<HtmlCanvasElement>()
            .ok()?;
        canvas
            .get_context("2d")
            .ok()??
            .dyn_into::<CanvasRenderingContext2d>()
            .ok()
    }

    // ---------- compute_layout ----------

    #[wasm_bindgen_test]
    fn layout_empty_data_returns_none() {
        assert!(compute_layout(500.0, 400.0, &[]).is_none());
    }

    #[wasm_bindgen_test]
    fn layout_zero_dimensions_returns_none() {
        let data = vec![DataPoint::new("A", 10)];
        assert!(compute_layout(0.0, 400.0, &data).is_none());
        assert!(compute_layout(500.0, 0.0, &data).is_none());
        assert!(compute_layout(-1.0, -1.0, &data).is_none());
    }

    #[wasm_bindgen_test]
    fn layout_produces_one_entry_per_data_point() {
        let data = vec![
            DataPoint::new("A", 10),
            DataPoint::new("B", 20),
            DataPoint::new("C", 15),
        ];
        let layout = compute_layout(500.0, 400.0, &data).unwrap();
        assert_eq!(layout.bar_rects.len(), 3);
        assert_eq!(layout.x_labels.len(), 3);
        assert_eq!(layout.grid_lines.len(), 6); // 5 steps + baseline
        assert_eq!(layout.bar_rects[0].label, "A");
        assert_eq!(layout.bar_rects[0].value, 10);
    }

    #[wasm_bindgen_test]
    fn layout_bars_shorter_than_max_do_not_exceed_available_height() {
        let data = vec![DataPoint::new("A", 100), DataPoint::new("B", 50)];
        let layout = compute_layout(500.0, 400.0, &data).unwrap();
        // Bar for value 100 should reach the "top" of the plot area
        // (below the axis padding) but not above it.
        assert!(layout.bar_rects[0].y >= layout.axis_padding - 1e-6);
        // Bar for value 50 is shorter than 100
        assert!(layout.bar_rects[1].height < layout.bar_rects[0].height);
    }

    #[wasm_bindgen_test]
    fn layout_negative_values_collapse_max_to_one() {
        let data = vec![DataPoint::new("A", -5)];
        let layout = compute_layout(500.0, 400.0, &data).unwrap();
        assert!((layout.max_value - 1.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn layout_x_labels_are_centered_under_slots() {
        let data = vec![DataPoint::new("A", 10), DataPoint::new("B", 20)];
        let layout = compute_layout(500.0, 400.0, &data).unwrap();
        // Two slots → each slot is (500 - left_padding)/2 wide
        let slot_center_delta = layout.x_labels[1].x - layout.x_labels[0].x;
        let expected_slot = (500.0 - layout.left_padding) / 2.0;
        assert!((slot_center_delta - expected_slot).abs() < 1e-6);
    }

    // ---------- find_bar_at ----------

    #[wasm_bindgen_test]
    fn find_bar_hits_inside_and_misses_outside() {
        let rects = vec![
            BarRect {
                x: 10.0,
                y: 20.0,
                width: 30.0,
                height: 50.0,
                label: "A".into(),
                value: 1,
            },
            BarRect {
                x: 50.0,
                y: 20.0,
                width: 30.0,
                height: 50.0,
                label: "B".into(),
                value: 2,
            },
        ];
        assert_eq!(
            find_bar_at(&rects, 20.0, 30.0).map(|b| &b.label),
            Some(&"A".to_string())
        );
        assert_eq!(
            find_bar_at(&rects, 60.0, 30.0).map(|b| &b.label),
            Some(&"B".to_string())
        );
        assert!(find_bar_at(&rects, 100.0, 30.0).is_none());
        assert!(find_bar_at(&rects, 0.0, 0.0).is_none());
        assert!(find_bar_at(&[], 20.0, 30.0).is_none());
    }

    // ---------- tooltip_left ----------

    #[wasm_bindgen_test]
    fn tooltip_left_does_not_flip_when_it_fits() {
        // 50 + 10 + 80 = 140 ≤ 500 → no flip
        assert!((tooltip_left(50.0, 80.0, 500.0, 10.0) - 60.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn tooltip_left_flips_when_overflowing() {
        // 450 + 10 + 80 = 540 > 500 → flip: 450 - 10 - 80 = 360
        assert!((tooltip_left(450.0, 80.0, 500.0, 10.0) - 360.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn tooltip_left_clamps_to_zero_when_very_wide() {
        // 10 + 10 + 600 = 620 > 500 → flip: 10 - 10 - 600 = -600 → clamp to 0
        assert!((tooltip_left(10.0, 600.0, 500.0, 10.0)).abs() < 1e-9);
    }

    // ---------- config defaults ----------

    #[wasm_bindgen_test]
    fn config_default_has_visible_bar_color() {
        let cfg = BarChartConfig::default();
        assert!(
            !cfg.bar_color.is_empty(),
            "default bar_color must be visible"
        );
        assert!(!cfg.grid_color.is_empty());
        assert!(!cfg.axis_color.is_empty());
    }

    // ---------- smoke tests ----------

    #[wasm_bindgen_test]
    fn draw_returns_bar_rects_for_hover() {
        let Some(context) = mock_context() else {
            return;
        };
        let data = vec![
            DataPoint::new("A", 10),
            DataPoint::new("B", 20),
            DataPoint::new("C", 15),
        ];
        let config = BarChartConfig::new("blue", "gray", "black");
        let rects = draw_bar_chart(&context, 500.0, 400.0, &data, &config);
        assert_eq!(rects.len(), 3);
    }

    #[wasm_bindgen_test]
    fn draw_with_empty_data_is_safe() {
        let Some(context) = mock_context() else {
            return;
        };
        let rects = draw_bar_chart(&context, 500.0, 400.0, &[], &BarChartConfig::default());
        assert!(rects.is_empty());
    }

    #[wasm_bindgen_test]
    fn draw_does_not_panic_on_tiny_canvas() {
        let Some(context) = mock_context() else {
            return;
        };
        let data = vec![DataPoint::new("A", 5)];
        let _ = draw_bar_chart(&context, 60.0, 40.0, &data, &BarChartConfig::default());
    }
}
