use std::f64::consts::PI;

use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement, MouseEvent, ResizeObserver, window,
};
use yew::prelude::*;

use crate::utils::number_format::format_int_with_commas;

// Config

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoughnutChartConfig {
    pub show_legend: bool,
}

impl Default for DoughnutChartConfig {
    fn default() -> Self {
        Self { show_legend: true }
    }
}

/// Deprecated alias — plural name was inconsistent with the Leptos API
/// (`DoughnutChartConfig`) and with `BarChartConfig`, `PieChartConfig`, etc.
#[deprecated(note = "use `DoughnutChartConfig` (singular) for consistency")]
pub type DoughnutChartConfigs = DoughnutChartConfig;

// Props

/// Each tuple is `(label, value, color)`.
#[derive(Clone, Properties, PartialEq, Debug, Eq)]
pub struct DoughnutChartProps {
    pub data: Vec<(String, i32, String)>,
    #[prop_or_default]
    pub config: DoughnutChartConfig,
}

// Layout (pure, testable)

#[derive(Clone, Debug, PartialEq)]
struct SliceGeometry {
    start_angle: f64,
    end_angle: f64,
    fill_color: String,
    label: String,
    value: i32,
}

#[derive(Clone, Debug, PartialEq)]
struct DoughnutLayout {
    center_x: f64,
    center_y: f64,
    outer_radius: f64,
    inner_radius: f64,
    slices: Vec<SliceGeometry>,
    total: f64,
}

fn compute_doughnut_layout(
    width: f64,
    height: f64,
    data: &[(String, i32, String)],
) -> Option<DoughnutLayout> {
    if data.is_empty() || width <= 0.0 || height <= 0.0 {
        return None;
    }

    let total: f64 = data.iter().map(|(_, v, _)| *v as f64).sum();
    if total <= 0.0 {
        return None;
    }

    let center_x = width / 2.0;
    let center_y = height / 2.0;
    // Fill the smaller canvas dimension exactly — matches the Leptos
    // version's "as large as possible" sizing so small containers don't
    // produce an undersized doughnut.
    let outer_radius = width.min(height) / 2.0;
    let inner_radius = outer_radius * 0.5;

    let mut slices = Vec::with_capacity(data.len());
    let mut start_angle = -PI / 2.0;

    for (label, value, color) in data {
        let sweep = (*value as f64 / total) * 2.0 * PI;
        let end_angle = start_angle + sweep;

        slices.push(SliceGeometry {
            start_angle,
            end_angle,
            fill_color: color.clone(),
            label: label.clone(),
            value: *value,
        });
        start_angle = end_angle;
    }

    Some(DoughnutLayout {
        center_x,
        center_y,
        outer_radius,
        inner_radius,
        slices,
        total,
    })
}

/// Hit-test: returns the slice under the given canvas-space point.
///
/// Handles the wrap-around between the last slice ending at `3π/2` and
/// `atan2` returning angles in `(-π, -π/2]` for points in the 10-to-12
/// o'clock region.
fn find_slice_at<'a>(layout: &'a DoughnutLayout, x: f64, y: f64) -> Option<&'a SliceGeometry> {
    let dx = x - layout.center_x;
    let dy = y - layout.center_y;
    let dist = (dx * dx + dy * dy).sqrt();

    if dist < layout.inner_radius || dist > layout.outer_radius {
        return None;
    }

    let mut angle = dy.atan2(dx);
    if angle < -PI / 2.0 {
        angle += 2.0 * PI;
    }

    layout
        .slices
        .iter()
        .find(|s| angle >= s.start_angle && angle <= s.end_angle)
}

fn tooltip_left(x: f64, tooltip_width: f64, canvas_width: f64, gap: f64) -> f64 {
    if x + gap + tooltip_width > canvas_width {
        (x - gap - tooltip_width).max(0.0)
    } else {
        x + gap
    }
}

// Drawing

fn get_context(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas
        .get_context("2d")
        .ok()??
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()
}

fn draw_doughnut_chart(
    context: &CanvasRenderingContext2d,
    width: f64,
    height: f64,
    data: &[(String, i32, String)],
) -> Option<DoughnutLayout> {
    context.clear_rect(0.0, 0.0, width, height);

    let layout = compute_doughnut_layout(width, height, data)?;

    // 1. Filled wedges.
    for slice in &layout.slices {
        let sweep = slice.end_angle - slice.start_angle;
        if sweep < 1e-9 {
            continue;
        }

        context.begin_path();
        context.set_fill_style_str(&slice.fill_color);
        context.move_to(layout.center_x, layout.center_y);
        let _ = context.arc(
            layout.center_x,
            layout.center_y,
            layout.outer_radius,
            slice.start_angle,
            slice.end_angle,
        );
        context.line_to(layout.center_x, layout.center_y);
        context.close_path();
        context.fill();
    }

    // 2. White separators between adjacent slices.
    if layout.slices.len() > 1 {
        context.set_stroke_style_str("white");
        context.set_line_width(2.0);
        for slice in &layout.slices {
            let cos = slice.start_angle.cos();
            let sin = slice.start_angle.sin();
            let x1 = layout.center_x + layout.inner_radius * cos;
            let y1 = layout.center_y + layout.inner_radius * sin;
            let x2 = layout.center_x + layout.outer_radius * cos;
            let y2 = layout.center_y + layout.outer_radius * sin;

            context.begin_path();
            context.move_to(x1, y1);
            context.line_to(x2, y2);
            context.stroke();
        }
    }

    // 3. Punch the hole once, after all slices.
    let _ = context.set_global_composite_operation("destination-out");
    context.begin_path();
    let _ = context.arc(
        layout.center_x,
        layout.center_y,
        layout.inner_radius,
        0.0,
        2.0 * PI,
    );
    context.fill();
    let _ = context.set_global_composite_operation("source-over");

    // 4. White rings on inner/outer edges to hide anti-aliasing fringe.
    //    The outer ring is pulled 1px inward so it doesn't clip now that
    //    outer_radius reaches the canvas edge.
    context.set_stroke_style_str("white");
    context.set_line_width(2.0);
    context.begin_path();
    let _ = context.arc(
        layout.center_x,
        layout.center_y,
        layout.outer_radius - 1.0,
        0.0,
        2.0 * PI,
    );
    context.stroke();
    context.begin_path();
    let _ = context.arc(
        layout.center_x,
        layout.center_y,
        layout.inner_radius,
        0.0,
        2.0 * PI,
    );
    context.stroke();

    Some(layout)
}

// Component

#[function_component]
pub fn DoughnutChart(props: &DoughnutChartProps) -> Html {
    let canvas_ref = use_node_ref();
    let tooltip_ref = use_node_ref();
    let dimensions = use_state(|| (0.0_f64, 0.0_f64));
    let layout_state = use_state(|| None::<DoughnutLayout>);

    // Effect 1: observe the canvas parent, keep `dimensions` up to date.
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

    // Effect 2: redraw when data or dimensions change; retain layout so
    // mousemove hit-testing can use it.
    {
        let canvas_ref = canvas_ref.clone();
        let layout_state = layout_state.clone();
        let data = props.data.clone();
        let (width, height) = *dimensions;

        use_effect_with((data, width, height), move |(data, width, height)| {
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

            let layout = draw_doughnut_chart(&context, *width, *height, data);
            layout_state.set(layout);
        });
    }

    // Hover: mousemove → hit-test → tooltip.
    let onmousemove = {
        let canvas_ref = canvas_ref.clone();
        let tooltip_ref = tooltip_ref.clone();
        let layout_state = layout_state.clone();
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

            let hovered = layout_state
                .as_ref()
                .and_then(|layout| find_slice_at(layout, x, y));

            if let Some(slice) = hovered {
                tooltip.set_inner_text(&format!(
                    "{}: {}",
                    slice.label,
                    format_int_with_commas(slice.value as i64),
                ));
                let _ = style.set_property("display", "block");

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

    // Markup mirrors the Leptos version's structure exactly.
    html! {
        <div style="width: 100%;">
            { if props.config.show_legend {
                html! {
                    <div style="display: flex; flex-direction: row; gap: 5px; flex-wrap: wrap; margin-bottom: 4px;">
                        { for props.data.iter().map(|(label, _value, color)| {
                            html! {
                                <div style="display: flex; flex-direction: row; align-items: center; gap: 2px;">
                                    <span style="font-size: 10px;">{ label }</span>
                                    <div style={format!(
                                        "background-color: {}; width: 10px; height: 10px; display: inline-block;",
                                        color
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

    // ---------- compute_doughnut_layout ----------

    #[wasm_bindgen_test]
    fn layout_empty_data_returns_none() {
        assert!(compute_doughnut_layout(500.0, 500.0, &[]).is_none());
    }

    #[wasm_bindgen_test]
    fn layout_zero_dimensions_return_none() {
        let data = vec![("A".into(), 10, "#f00".into())];
        assert!(compute_doughnut_layout(0.0, 500.0, &data).is_none());
        assert!(compute_doughnut_layout(500.0, 0.0, &data).is_none());
        assert!(compute_doughnut_layout(-1.0, -1.0, &data).is_none());
    }

    #[wasm_bindgen_test]
    fn layout_zero_total_returns_none() {
        let data = vec![
            ("A".into(), 0, "#f00".into()),
            ("B".into(), 0, "#0f0".into()),
        ];
        assert!(compute_doughnut_layout(500.0, 500.0, &data).is_none());
    }

    #[wasm_bindgen_test]
    fn layout_radius_fills_smaller_dimension() {
        let data = vec![("A".into(), 10, "#f00".into())];
        // Wider than tall → driven by height
        let l1 = compute_doughnut_layout(500.0, 300.0, &data).unwrap();
        assert!((l1.outer_radius - 150.0).abs() < 1e-9);
        // Taller than wide → driven by width
        let l2 = compute_doughnut_layout(300.0, 500.0, &data).unwrap();
        assert!((l2.outer_radius - 150.0).abs() < 1e-9);
        // Square → half the side
        let l3 = compute_doughnut_layout(400.0, 400.0, &data).unwrap();
        assert!((l3.outer_radius - 200.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn layout_inner_radius_is_half_of_outer() {
        let data = vec![("A".into(), 10, "#f00".into())];
        let layout = compute_doughnut_layout(500.0, 500.0, &data).unwrap();
        assert!((layout.inner_radius - layout.outer_radius * 0.5).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn layout_slice_angles_span_full_circle() {
        let data = vec![
            ("A".into(), 25, "#f00".into()),
            ("B".into(), 25, "#0f0".into()),
            ("C".into(), 50, "#00f".into()),
        ];
        let layout = compute_doughnut_layout(500.0, 500.0, &data).unwrap();

        assert_eq!(layout.slices.len(), 3);
        assert!((layout.slices[1].start_angle - layout.slices[0].end_angle).abs() < 1e-9);
        assert!((layout.slices[2].start_angle - layout.slices[1].end_angle).abs() < 1e-9);
        let total_sweep: f64 = layout
            .slices
            .iter()
            .map(|s| s.end_angle - s.start_angle)
            .sum();
        assert!((total_sweep - 2.0 * PI).abs() < 1e-9);
        assert!((layout.slices[0].start_angle + PI / 2.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn layout_slice_sweeps_are_proportional_to_values() {
        let data = vec![
            ("A".into(), 10, "#f00".into()),
            ("B".into(), 30, "#0f0".into()),
        ];
        let layout = compute_doughnut_layout(500.0, 500.0, &data).unwrap();
        let a_sweep = layout.slices[0].end_angle - layout.slices[0].start_angle;
        let b_sweep = layout.slices[1].end_angle - layout.slices[1].start_angle;
        assert!((b_sweep / a_sweep - 3.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn layout_single_slice_gets_full_circle() {
        let data = vec![("Only".into(), 100, "#f00".into())];
        let layout = compute_doughnut_layout(500.0, 500.0, &data).unwrap();
        let sweep = layout.slices[0].end_angle - layout.slices[0].start_angle;
        assert!((sweep - 2.0 * PI).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn layout_zero_value_slices_get_zero_sweep() {
        let data = vec![
            ("A".into(), 50, "#f00".into()),
            ("B".into(), 0, "#0f0".into()),
            ("C".into(), 50, "#00f".into()),
        ];
        let layout = compute_doughnut_layout(500.0, 500.0, &data).unwrap();
        let b_sweep = layout.slices[1].end_angle - layout.slices[1].start_angle;
        assert!(b_sweep < 1e-9);
    }

    // ---------- find_slice_at ----------

    /// Four equal quadrants starting at 12 o'clock:
    /// A = 12→3, B = 3→6, C = 6→9, D = 9→12.
    fn quadrant_layout() -> DoughnutLayout {
        let data = vec![
            ("A".into(), 25, "#f00".into()),
            ("B".into(), 25, "#0f0".into()),
            ("C".into(), 25, "#00f".into()),
            ("D".into(), 25, "#ff0".into()),
        ];
        compute_doughnut_layout(500.0, 500.0, &data).unwrap()
    }

    #[wasm_bindgen_test]
    fn find_slice_returns_none_at_center() {
        let layout = quadrant_layout();
        assert!(find_slice_at(&layout, layout.center_x, layout.center_y).is_none());
    }

    #[wasm_bindgen_test]
    fn find_slice_returns_none_in_hole() {
        let layout = quadrant_layout();
        // 40px below center → inside inner_radius (125)
        assert!(find_slice_at(&layout, 250.0, 290.0).is_none());
    }

    #[wasm_bindgen_test]
    fn find_slice_returns_none_outside_ring() {
        let layout = quadrant_layout();
        assert!(find_slice_at(&layout, 10.0, 10.0).is_none());
    }

    #[wasm_bindgen_test]
    fn find_slice_maps_clock_positions_to_quadrants() {
        let layout = quadrant_layout();
        let r = (layout.inner_radius + layout.outer_radius) / 2.0;
        let cx = layout.center_x;
        let cy = layout.center_y;

        // 1 o'clock (-30° from +x): angle -π/6 → slice A
        let x = cx + r * (-PI / 6.0).cos();
        let y = cy + r * (-PI / 6.0).sin();
        assert_eq!(
            find_slice_at(&layout, x, y).map(|s| s.label.as_str()),
            Some("A")
        );

        // 5 o'clock (+60° from +x): angle π/3 → slice B
        let x = cx + r * (PI / 3.0).cos();
        let y = cy + r * (PI / 3.0).sin();
        assert_eq!(
            find_slice_at(&layout, x, y).map(|s| s.label.as_str()),
            Some("B")
        );

        // 7 o'clock (+120° from +x): angle 2π/3 → slice C
        let x = cx + r * (2.0 * PI / 3.0).cos();
        let y = cy + r * (2.0 * PI / 3.0).sin();
        assert_eq!(
            find_slice_at(&layout, x, y).map(|s| s.label.as_str()),
            Some("C")
        );

        // 11 o'clock (-150° from +x): atan2 gives -5π/6, wraps to 7π/6 → slice D
        let x = cx + r * (-5.0 * PI / 6.0).cos();
        let y = cy + r * (-5.0 * PI / 6.0).sin();
        assert_eq!(
            find_slice_at(&layout, x, y).map(|s| s.label.as_str()),
            Some("D")
        );
    }

    #[wasm_bindgen_test]
    fn find_slice_handles_wrap_region_just_left_of_twelve() {
        let layout = quadrant_layout();
        let r = (layout.inner_radius + layout.outer_radius) / 2.0;
        let angle = -PI / 2.0 - 0.17;
        let x = layout.center_x + r * angle.cos();
        let y = layout.center_y + r * angle.sin();
        assert_eq!(
            find_slice_at(&layout, x, y).map(|s| s.label.as_str()),
            Some("D"),
        );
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
    fn config_default_enables_legend() {
        let cfg = DoughnutChartConfig::default();
        assert!(
            cfg.show_legend,
            "legend must be on by default (matches prop_or(true) intent)"
        );
    }

    // ---------- smoke tests ----------

    #[wasm_bindgen_test]
    fn draw_returns_layout_for_hover() {
        let Some(context) = mock_context() else {
            return;
        };
        let data = vec![
            ("A".into(), 10, "#ff0000".into()),
            ("B".into(), 20, "#00ff00".into()),
            ("C".into(), 30, "#0000ff".into()),
        ];
        assert!(draw_doughnut_chart(&context, 500.0, 500.0, &data).is_some());
    }

    #[wasm_bindgen_test]
    fn draw_returns_none_on_empty_data() {
        let Some(context) = mock_context() else {
            return;
        };
        assert!(draw_doughnut_chart(&context, 500.0, 500.0, &[]).is_none());
    }

    #[wasm_bindgen_test]
    fn draw_returns_none_on_zero_total() {
        let Some(context) = mock_context() else {
            return;
        };
        let data = vec![("A".into(), 0, "#f00".into())];
        assert!(draw_doughnut_chart(&context, 500.0, 500.0, &data).is_none());
    }

    #[wasm_bindgen_test]
    fn draw_single_slice_does_not_panic() {
        let Some(context) = mock_context() else {
            return;
        };
        let data = vec![("Only".into(), 100, "#f00".into())];
        assert!(draw_doughnut_chart(&context, 500.0, 500.0, &data).is_some());
    }

    #[wasm_bindgen_test]
    fn draw_does_not_panic_on_tiny_canvas() {
        let Some(context) = mock_context() else {
            return;
        };
        let data = vec![("A".into(), 10, "#f00".into())];
        let _ = draw_doughnut_chart(&context, 60.0, 60.0, &data);
    }
}
