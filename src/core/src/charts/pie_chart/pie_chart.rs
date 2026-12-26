use std::f64::consts::PI;

use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement, MouseEvent, ResizeObserver, window,
};
use yew::prelude::*;

use crate::utils::number_format::format_int_with_commas;

// ============================================================================
// Config
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PieChartConfig {
    /// Deprecated — kept for backward compatibility; the pie chart never reads
    /// this field. Use `show_legend` to control the legend.
    pub text_align: String,
    pub show_legend: bool,
}

impl Default for PieChartConfig {
    fn default() -> Self {
        Self {
            text_align: "center".into(),
            show_legend: true,
        }
    }
}

// ============================================================================
// Data
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataPoint {
    pub name: String,
    pub value: i32,
    pub color: String,
}

impl DataPoint {
    pub fn new(name: &str, value: i32, color: &str) -> Self {
        Self {
            name: name.into(),
            value,
            color: color.into(),
        }
    }
}

// ============================================================================
// Props
// ============================================================================

#[derive(Clone, Properties, PartialEq, Debug, Eq)]
pub struct PieChartProps {
    pub data: Vec<DataPoint>,
    #[prop_or_default]
    pub config: PieChartConfig,
}

// ============================================================================
// Layout (pure, testable)
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct SlicePos {
    pub start_angle: f64,
    pub end_angle: f64,
    pub radius: f64,
    pub center_x: f64,
    pub center_y: f64,
    pub name: String,
    pub value: i32,
}

#[derive(Clone, Debug, PartialEq)]
struct PieLayout {
    slices: Vec<SlicePos>,
    center_x: f64,
    center_y: f64,
    radius: f64,
    total: f64,
}

fn compute_pie_layout(width: f64, height: f64, data: &[DataPoint]) -> Option<PieLayout> {
    if data.is_empty() || width <= 0.0 || height <= 0.0 {
        return None;
    }

    let center_x = width / 2.0;
    let center_y = height / 2.0;
    let radius = (width.min(height) / 2.0) - 5.0;

    // A non-positive radius makes `arc()` fail with IndexSizeError in wasm,
    // which blanks the whole chart. Bail out cleanly instead.
    if radius <= 0.0 {
        return None;
    }

    let total: f64 = data.iter().map(|d| d.value as f64).sum();
    if total <= 0.0 {
        return None;
    }

    let mut start_angle = 0.0_f64;
    let mut slices = Vec::with_capacity(data.len());

    for point in data {
        let slice_angle = point.value as f64 / total * 2.0 * PI;
        let end_angle = start_angle + slice_angle;

        slices.push(SlicePos {
            start_angle,
            end_angle,
            radius,
            center_x,
            center_y,
            name: point.name.clone(),
            value: point.value,
        });

        start_angle = end_angle;
    }

    Some(PieLayout {
        slices,
        center_x,
        center_y,
        radius,
        total,
    })
}

/// Wrap `atan2`'s `(-π, π]` output into `[min, min + 2π)`.
fn normalize_angle(angle: f64, min: f64) -> f64 {
    if angle < min { angle + 2.0 * PI } else { angle }
}

fn find_slice_at<'a>(slices: &'a [SlicePos], x: f64, y: f64) -> Option<&'a SlicePos> {
    slices.iter().find(|s| {
        let dx = x - s.center_x;
        let dy = y - s.center_y;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > s.radius {
            return false;
        }
        let angle = normalize_angle(dy.atan2(dx), 0.0);
        angle >= s.start_angle && angle <= s.end_angle
    })
}

fn tooltip_left(x: f64, tooltip_width: f64, canvas_width: f64, gap: f64) -> f64 {
    if x + gap + tooltip_width > canvas_width {
        (x - gap - tooltip_width).max(0.0)
    } else {
        x + gap
    }
}

// ============================================================================
// Drawing
// ============================================================================

fn get_context(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas
        .get_context("2d")
        .ok()??
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()
}

/// Draw the pie chart and return the slice positions so the caller can
/// retain them for hover hit-testing.
///
/// Signature kept as `&PieChartProps` for backward compatibility with the
/// existing public API. Return type widened from `()` to `Vec<SlicePos>`;
/// callers who ignore the return value are unaffected.
pub fn draw_pie_chart(
    context: &CanvasRenderingContext2d,
    width: f64,
    height: f64,
    props: &PieChartProps,
) -> Vec<SlicePos> {
    context.clear_rect(0.0, 0.0, width, height);

    let Some(layout) = compute_pie_layout(width, height, &props.data) else {
        return vec![];
    };

    for (i, slice) in layout.slices.iter().enumerate() {
        context.begin_path();
        context.move_to(slice.center_x, slice.center_y);
        let _ = context.arc(
            slice.center_x,
            slice.center_y,
            slice.radius,
            slice.start_angle,
            slice.end_angle,
        );
        context.close_path();
        context.set_fill_style_str(&props.data[i].color);
        context.fill();
    }

    layout.slices
}

// ============================================================================
// Component
// ============================================================================

#[function_component]
pub fn PieChart(props: &PieChartProps) -> Html {
    let canvas_ref = use_node_ref();
    let tooltip_ref = use_node_ref();
    let dimensions = use_state(|| (0.0_f64, 0.0_f64));
    let slice_positions = use_state(Vec::<SlicePos>::new);

    // Effect 1: ResizeObserver on the canvas parent.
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
                        dims_cb.set((w, w * 0.8));
                    }
                }
            });

            let cb_fn: &js_sys::Function = closure.as_ref().unchecked_ref();
            let Ok(observer) = ResizeObserver::new(cb_fn) else {
                return empty_cleanup;
            };
            observer.observe(&parent);

            let w = parent.client_width() as f64;
            dimensions.set((w, w * 0.8));

            Box::new(move || {
                observer.disconnect();
                drop(closure);
            })
        });
    }

    // Effect 2: redraw on data or size change; retain slice positions
    // for hover hit-testing.
    {
        let canvas_ref = canvas_ref.clone();
        let slice_positions = slice_positions.clone();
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

                if context.reset_transform().is_err() {
                    return;
                }
                if context.scale(dpr, dpr).is_err() {
                    return;
                }

                // Construct a minimal props shell for `draw_pie_chart`, since
                // the public fn takes `&PieChartProps`.
                let shell = PieChartProps {
                    data: data.clone(),
                    config: config.clone(),
                };
                let slices = draw_pie_chart(&context, *width, *height, &shell);
                slice_positions.set(slices);
            },
        );
    }

    // Hover: hit-test → tooltip.
    let onmousemove = {
        let canvas_ref = canvas_ref.clone();
        let tooltip_ref = tooltip_ref.clone();
        let slice_positions = slice_positions.clone();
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

            let hovered = find_slice_at(&slice_positions, x, y);

            if let Some(slice) = hovered {
                let _ = style.set_property("display", "block");
                tooltip.set_inner_text(&format!(
                    "{}: {}",
                    slice.name,
                    format_int_with_commas(slice.value as i64),
                ));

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

    // Markup mirrors the Leptos structure exactly.
    html! {
        <div style="width: 100%;">
            { if props.config.show_legend {
                html! {
                    <div style="display: flex; flex-direction: row; gap: 5px; flex-wrap: wrap; margin-bottom: 4px;">
                        { for props.data.iter().map(|dp| {
                            html! {
                                <div style="display: flex; flex-direction: row; align-items: center; gap: 2px;">
                                    <span style="font-size: 10px;">{ &dp.name }</span>
                                    <div style={format!(
                                        "background-color: {}; width: 10px; height: 10px; display: inline-block;",
                                        dp.color
                                    )}></div>
                                </div>
                            }
                        }) }
                    </div>
                }
            } else {
                Html::default()
            } }
            <div style="position: relative;">
                <canvas
                    ref={canvas_ref}
                    style="width: 100%; height: 100%;"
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
                    "
                />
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

    fn sample_props() -> PieChartProps {
        PieChartProps {
            data: vec![
                DataPoint::new("A", 10, "#ff0000"),
                DataPoint::new("B", 20, "#00ff00"),
                DataPoint::new("C", 30, "#0000ff"),
                DataPoint::new("D", 40, "#ffff00"),
            ],
            config: PieChartConfig::default(),
        }
    }

    // ---------- compute_pie_layout ----------

    #[wasm_bindgen_test]
    fn layout_empty_data_returns_none() {
        assert!(compute_pie_layout(800.0, 600.0, &[]).is_none());
    }

    #[wasm_bindgen_test]
    fn layout_zero_dimensions_return_none() {
        let data = vec![DataPoint::new("A", 10, "#f00")];
        assert!(compute_pie_layout(0.0, 600.0, &data).is_none());
        assert!(compute_pie_layout(800.0, 0.0, &data).is_none());
        assert!(compute_pie_layout(-1.0, -1.0, &data).is_none());
    }

    #[wasm_bindgen_test]
    fn layout_tiny_canvas_returns_none() {
        // radius = min(w,h)/2 - 5 → 4/2 - 5 = -3 → None
        let data = vec![DataPoint::new("A", 10, "#f00")];
        assert!(compute_pie_layout(4.0, 4.0, &data).is_none());
        // Exactly at the edge: 10/2 - 5 = 0 → None
        assert!(compute_pie_layout(10.0, 10.0, &data).is_none());
        // Just above: 12/2 - 5 = 1 → Some
        assert!(compute_pie_layout(12.0, 12.0, &data).is_some());
    }

    #[wasm_bindgen_test]
    fn layout_zero_total_returns_none() {
        let data = vec![
            DataPoint::new("A", 0, "#f00"),
            DataPoint::new("B", 0, "#0f0"),
        ];
        assert!(compute_pie_layout(800.0, 600.0, &data).is_none());
    }

    #[wasm_bindgen_test]
    fn layout_slice_angles_span_full_circle() {
        let data = vec![
            DataPoint::new("A", 25, "#f00"),
            DataPoint::new("B", 25, "#0f0"),
            DataPoint::new("C", 50, "#00f"),
        ];
        let layout = compute_pie_layout(800.0, 600.0, &data).unwrap();

        assert_eq!(layout.slices.len(), 3);
        // Contiguous
        assert!((layout.slices[1].start_angle - layout.slices[0].end_angle).abs() < 1e-9);
        assert!((layout.slices[2].start_angle - layout.slices[1].end_angle).abs() < 1e-9);
        // Total sweep = 2π
        let total_sweep: f64 = layout
            .slices
            .iter()
            .map(|s| s.end_angle - s.start_angle)
            .sum();
        assert!((total_sweep - 2.0 * PI).abs() < 1e-9);
        // First slice starts at angle 0 (3 o'clock) — matches Leptos
        assert!(layout.slices[0].start_angle.abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn layout_slice_sweeps_are_proportional_to_values() {
        let data = vec![
            DataPoint::new("A", 10, "#f00"),
            DataPoint::new("B", 30, "#0f0"),
        ];
        let layout = compute_pie_layout(800.0, 600.0, &data).unwrap();
        let a_sweep = layout.slices[0].end_angle - layout.slices[0].start_angle;
        let b_sweep = layout.slices[1].end_angle - layout.slices[1].start_angle;
        assert!((b_sweep / a_sweep - 3.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn layout_radius_is_half_of_min_dimension_less_five() {
        let data = vec![DataPoint::new("A", 10, "#f00")];
        // width < height → radius from width
        let l1 = compute_pie_layout(300.0, 500.0, &data).unwrap();
        assert!((l1.radius - (150.0 - 5.0)).abs() < 1e-9);
        // height < width → radius from height
        let l2 = compute_pie_layout(500.0, 300.0, &data).unwrap();
        assert!((l2.radius - (150.0 - 5.0)).abs() < 1e-9);
    }

    // ---------- normalize_angle ----------

    #[wasm_bindgen_test]
    fn normalize_angle_wraps_negative_into_positive() {
        assert!((normalize_angle(-PI / 2.0, 0.0) - (3.0 * PI / 2.0)).abs() < 1e-9);
        assert!((normalize_angle(-PI / 4.0, 0.0) - (7.0 * PI / 4.0)).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn normalize_angle_leaves_positive_untouched() {
        assert!((normalize_angle(PI / 4.0, 0.0) - PI / 4.0).abs() < 1e-9);
        assert!((normalize_angle(PI, 0.0) - PI).abs() < 1e-9);
    }

    // ---------- find_slice_at ----------

    fn quadrant_pie() -> Vec<SlicePos> {
        let data = vec![
            DataPoint::new("A", 25, "#f00"), // 0 → π/2  (3→6 o'clock)
            DataPoint::new("B", 25, "#0f0"), // π/2 → π  (6→9)
            DataPoint::new("C", 25, "#00f"), // π → 3π/2 (9→12)
            DataPoint::new("D", 25, "#ff0"), // 3π/2 → 2π (12→3)
        ];
        compute_pie_layout(800.0, 800.0, &data).unwrap().slices
    }

    #[wasm_bindgen_test]
    fn find_slice_maps_clock_positions_to_quadrants() {
        let slices = quadrant_pie();
        let cx = slices[0].center_x;
        let cy = slices[0].center_y;
        let r = slices[0].radius / 2.0;

        // 4:30 → angle π/4 → slice A (0 → π/2)
        let x = cx + r * (PI / 4.0).cos();
        let y = cy + r * (PI / 4.0).sin();
        assert_eq!(
            find_slice_at(&slices, x, y).map(|s| s.name.as_str()),
            Some("A")
        );

        // 7:30 → angle 3π/4 → slice B (π/2 → π)
        let x = cx + r * (3.0 * PI / 4.0).cos();
        let y = cy + r * (3.0 * PI / 4.0).sin();
        assert_eq!(
            find_slice_at(&slices, x, y).map(|s| s.name.as_str()),
            Some("B")
        );

        // 10:30 → angle -3π/4 → wraps to 5π/4 → slice C (π → 3π/2)
        let x = cx + r * (-3.0 * PI / 4.0).cos();
        let y = cy + r * (-3.0 * PI / 4.0).sin();
        assert_eq!(
            find_slice_at(&slices, x, y).map(|s| s.name.as_str()),
            Some("C")
        );

        // 1:30 → angle -π/4 → wraps to 7π/4 → slice D (3π/2 → 2π)
        let x = cx + r * (-PI / 4.0).cos();
        let y = cy + r * (-PI / 4.0).sin();
        assert_eq!(
            find_slice_at(&slices, x, y).map(|s| s.name.as_str()),
            Some("D")
        );
    }

    #[wasm_bindgen_test]
    fn find_slice_returns_none_outside_radius() {
        let slices = quadrant_pie();
        let cx = slices[0].center_x;
        let cy = slices[0].center_y;
        let r = slices[0].radius + 50.0;
        let x = cx + r * (PI / 4.0).cos();
        let y = cy + r * (PI / 4.0).sin();
        assert!(find_slice_at(&slices, x, y).is_none());
    }

    #[wasm_bindgen_test]
    fn find_slice_returns_none_for_empty() {
        assert!(find_slice_at(&[], 100.0, 100.0).is_none());
    }

    // ---------- tooltip_left ----------

    #[wasm_bindgen_test]
    fn tooltip_left_does_not_flip_when_it_fits() {
        assert!((tooltip_left(50.0, 80.0, 500.0, 10.0) - 60.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn tooltip_left_flips_when_overflowing() {
        assert!((tooltip_left(450.0, 80.0, 500.0, 10.0) - 360.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn tooltip_left_clamps_to_zero_when_very_wide() {
        assert!((tooltip_left(10.0, 600.0, 500.0, 10.0)).abs() < 1e-9);
    }

    // ---------- config defaults ----------

    #[wasm_bindgen_test]
    fn config_default_matches_leptos() {
        let c = PieChartConfig::default();
        assert!(c.show_legend, "legend must be on by default");
        assert_eq!(
            c.text_align, "center",
            "text_align default preserves old intent"
        );
    }

    // ---------- smoke tests ----------

    #[wasm_bindgen_test]
    fn draw_returns_slices_for_hover() {
        let Some(context) = mock_context() else {
            return;
        };
        let props = sample_props();
        let slices = draw_pie_chart(&context, 800.0, 600.0, &props);
        assert_eq!(slices.len(), 4);
        // Sanity: each slice's value matches the input
        assert_eq!(slices[0].value, 10);
        assert_eq!(slices[3].value, 40);
    }

    #[wasm_bindgen_test]
    fn draw_with_empty_data_returns_empty() {
        let Some(context) = mock_context() else {
            return;
        };
        let props = PieChartProps {
            data: vec![],
            config: PieChartConfig::default(),
        };
        assert!(draw_pie_chart(&context, 800.0, 600.0, &props).is_empty());
    }

    #[wasm_bindgen_test]
    fn draw_zero_total_returns_empty() {
        let Some(context) = mock_context() else {
            return;
        };
        let props = PieChartProps {
            data: vec![DataPoint::new("A", 0, "#f00")],
            config: PieChartConfig::default(),
        };
        assert!(draw_pie_chart(&context, 800.0, 600.0, &props).is_empty());
    }

    #[wasm_bindgen_test]
    fn draw_does_not_panic_on_tiny_canvas() {
        let Some(context) = mock_context() else {
            return;
        };
        let props = sample_props();
        // radius <= 0 → clean early-return path, no IndexSizeError
        let _ = draw_pie_chart(&context, 4.0, 4.0, &props);
    }
}
