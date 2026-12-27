use std::f64::consts::PI;

use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement, MouseEvent, ResizeObserver, window,
};
use yew::prelude::*;

use crate::utils::number_format::format_int_with_commas;

// Config

#[derive(Clone, Debug, PartialEq)]
pub struct PolarAreaChartConfig {
    pub show_legend: bool,
    pub show_grid: bool,
    pub num_grid_rings: usize,
    pub grid_color: String,
    pub label_color: String,
    pub fill_opacity: f64,
}

impl Default for PolarAreaChartConfig {
    fn default() -> Self {
        Self {
            show_legend: true,
            show_grid: true,
            num_grid_rings: 4,
            grid_color: "#e5e7eb".into(),
            label_color: "#6b7280".into(),
            fill_opacity: 0.85,
        }
    }
}

// Data

#[derive(Clone, Debug, PartialEq)]
pub struct DataPoint {
    pub name: String,
    pub value: f64,
    pub color: String,
}

impl DataPoint {
    pub fn new(name: &str, value: f64, color: &str) -> Self {
        Self {
            name: name.into(),
            value,
            color: color.into(),
        }
    }
}

// Props

#[derive(Clone, PartialEq, Properties)]
pub struct PolarAreaChartProps {
    pub data: Vec<DataPoint>,
    #[prop_or_default]
    pub config: PolarAreaChartConfig,
}

// Layout (private; tests access via `super::*`)

#[derive(Clone, Debug, PartialEq)]
struct SlicePos {
    start_angle: f64,
    end_angle: f64,
    slice_radius: f64,
    center_x: f64,
    center_y: f64,
    name: String,
    value: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct GridRing {
    radius: f64,
    value: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct PolarLayout {
    slices: Vec<SlicePos>,
    grid_rings: Vec<GridRing>,
    center_x: f64,
    center_y: f64,
    max_radius: f64,
    max_value: f64,
    label_font_size: f64,
}

fn with_alpha(hex_color: &str, opacity: f64) -> String {
    let alpha_byte = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("{}{:02x}", hex_color, alpha_byte)
}

fn normalize_angle(angle: f64, min: f64) -> f64 {
    if angle < min { angle + 2.0 * PI } else { angle }
}

fn angle_in_slice(angle: f64, start: f64, end: f64) -> bool {
    if start <= end {
        angle >= start && angle <= end
    } else {
        // slice wraps across the 0/2π boundary (e.g. crosses 3 o'clock)
        angle >= start || angle <= end
    }
}

fn tooltip_left(x: f64, tooltip_width: f64, canvas_width: f64, gap: f64) -> f64 {
    if x + gap + tooltip_width > canvas_width {
        (x - gap - tooltip_width).max(0.0)
    } else {
        x + gap
    }
}

fn compute_polar_layout(
    width: f64,
    height: f64,
    data: &[DataPoint],
    config: &PolarAreaChartConfig,
) -> Option<PolarLayout> {
    if data.is_empty() || width <= 0.0 || height <= 0.0 {
        return None;
    }

    let label_margin = (height.min(width) * 0.12).clamp(20.0, 40.0);
    let center_x = width / 2.0;
    let center_y = height / 2.0;
    let max_radius = (width.min(height) / 2.0 - label_margin).max(10.0);

    let max_value = data.iter().map(|d| d.value).reduce(f64::max)?;
    if max_value <= 0.0 {
        return None;
    }

    let num_slices = data.len();
    let slice_angle = 2.0 * PI / num_slices as f64;
    let gap = (slice_angle * 0.04).min(0.04);

    let mut slices = Vec::with_capacity(num_slices);
    for (i, point) in data.iter().enumerate() {
        let raw_start = -PI / 2.0 + i as f64 * slice_angle;
        let raw_end = raw_start + slice_angle;
        let start_angle = normalize_angle(raw_start + gap / 2.0, 0.0);
        let end_angle = normalize_angle(raw_end - gap / 2.0, 0.0);

        // square-root scaling — a slice's visual area grows with radius squared,
        // so scaling radius linearly with value would exaggerate larger values
        let ratio = (point.value.max(0.0) / max_value).sqrt();
        let slice_radius = max_radius * ratio;

        slices.push(SlicePos {
            start_angle,
            end_angle,
            slice_radius,
            center_x,
            center_y,
            name: point.name.clone(),
            value: point.value,
        });
    }

    let num_rings = config.num_grid_rings.max(1);
    let grid_rings: Vec<GridRing> = (1..=num_rings)
        .map(|i| GridRing {
            radius: max_radius * (i as f64 / num_rings as f64),
            value: max_value * (i as f64 / num_rings as f64),
        })
        .collect();

    let label_font_size = (max_radius * 0.08).clamp(8.0, 11.0);

    Some(PolarLayout {
        slices,
        grid_rings,
        center_x,
        center_y,
        max_radius,
        max_value,
        label_font_size,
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

fn draw_polar_area_chart(
    context: &CanvasRenderingContext2d,
    width: f64,
    height: f64,
    data: &[DataPoint],
    config: &PolarAreaChartConfig,
) -> Vec<SlicePos> {
    let Some(layout) = compute_polar_layout(width, height, data, config) else {
        return vec![];
    };

    context.clear_rect(0.0, 0.0, width, height);

    if config.show_grid {
        context.set_stroke_style_str(&config.grid_color);
        context.set_line_width(1.0);
        for ring in &layout.grid_rings {
            context.begin_path();
            let _ = context.arc(layout.center_x, layout.center_y, ring.radius, 0.0, 2.0 * PI);
            context.stroke();
        }

        context.set_fill_style_str(&config.label_color);
        context.set_font(&format!("{}px Arial", layout.label_font_size));
        context.set_text_align("center");
        context.set_text_baseline("middle");
        for ring in &layout.grid_rings {
            let _ = context.fill_text(
                &format_int_with_commas(ring.value.round() as i64),
                layout.center_x,
                layout.center_y - ring.radius,
            );
        }
    }

    for (i, slice) in layout.slices.iter().enumerate() {
        // Color comes from caller's data (layout doesn't carry it);
        // safe today because slices is built 1:1 from data by index.
        let color = &data[i].color;

        context.set_fill_style_str(&with_alpha(color, config.fill_opacity));
        context.begin_path();
        context.move_to(layout.center_x, layout.center_y);
        let _ = context.arc(
            layout.center_x,
            layout.center_y,
            slice.slice_radius,
            slice.start_angle,
            slice.end_angle,
        );
        context.close_path();
        context.fill();

        context.set_stroke_style_str(color);
        context.set_line_width(1.5);
        context.stroke();
    }

    layout.slices
}

fn find_slice_at<'a>(slices: &'a [SlicePos], x: f64, y: f64) -> Option<&'a SlicePos> {
    slices.iter().find(|s| {
        let dx = x - s.center_x;
        let dy = y - s.center_y;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > s.slice_radius {
            return false;
        }
        let angle = normalize_angle(dy.atan2(dx), 0.0);
        angle_in_slice(angle, s.start_angle, s.end_angle)
    })
}

// Component

#[function_component]
pub fn PolarAreaChart(props: &PolarAreaChartProps) -> Html {
    let canvas_ref = use_node_ref();
    let tooltip_ref = use_node_ref();
    let dimensions = use_state(|| (0.0_f64, 0.0_f64));
    let slice_positions = use_state(Vec::<SlicePos>::new);

    // Effect 1: ResizeObserver on the canvas parent. Height ratio is 0.8.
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

    // Effect 2: redraw on data / config / dimensions change.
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

                let slices = draw_polar_area_chart(&context, *width, *height, data, config);
                slice_positions.set(slices);
            },
        );
    }

    // Hover: hit-test -> tooltip.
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
                // Match Leptos order: text first, then display block,
                // then read offset_width (which reflects the new content).
                tooltip.set_inner_text(&format!(
                    "{}: {}",
                    slice.name,
                    format_int_with_commas(slice.value.round() as i64),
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

    let onmouseleave = {
        let tooltip_ref = tooltip_ref.clone();
        Callback::from(move |_: MouseEvent| {
            if let Some(tooltip) = tooltip_ref.cast::<HtmlElement>() {
                let _ = tooltip.style().set_property("display", "none");
            }
        })
    };

    // Markup mirrors the Leptos structure exactly — flex column layout,
    // inner container has `flex: 1; min-height: 0` so the canvas fills
    // whatever vertical space the legend leaves behind.
    html! {
        <div style="width: 100%; height: 100%; display: flex; flex-direction: column;">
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
            <div style="position: relative; flex: 1; min-height: 0;">
                <canvas
                    ref={canvas_ref}
                    style="width: 100%; height: 100%;"
                    onmousemove={onmousemove}
                    onmouseleave={onmouseleave}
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

    fn sample_data() -> Vec<DataPoint> {
        vec![
            DataPoint::new("Mon", 12.0, "#4f46e5"),
            DataPoint::new("Tue", 19.0, "#e11d48"),
            DataPoint::new("Wed", 7.0, "#0891b2"),
            DataPoint::new("Thu", 15.0, "#16a34a"),
            DataPoint::new("Fri", 22.0, "#d97706"),
        ]
    }

    fn radius_test_data() -> Vec<DataPoint> {
        vec![
            DataPoint::new("A", 100.0, "#000"),
            DataPoint::new("B", 25.0, "#111"),
            DataPoint::new("C", 4.0, "#222"),
        ]
    }

    fn three_equal_slices() -> Vec<DataPoint> {
        vec![
            DataPoint::new("A", 10.0, "#000"),
            DataPoint::new("B", 10.0, "#111"),
            DataPoint::new("C", 10.0, "#222"),
        ]
    }

    fn point_at(cx: f64, cy: f64, angle: f64, dist: f64) -> (f64, f64) {
        (cx + dist * angle.cos(), cy + dist * angle.sin())
    }

    // layout: edge cases

    #[wasm_bindgen_test]
    fn empty_data_produces_no_layout() {
        assert!(
            compute_polar_layout(500.0, 500.0, &[], &PolarAreaChartConfig::default()).is_none()
        );
    }

    #[wasm_bindgen_test]
    fn non_positive_max_produces_no_layout() {
        let zeros = vec![
            DataPoint::new("A", 0.0, "#000"),
            DataPoint::new("B", 0.0, "#111"),
        ];
        let negatives = vec![
            DataPoint::new("A", -5.0, "#000"),
            DataPoint::new("B", -3.0, "#111"),
        ];
        let config = PolarAreaChartConfig::default();
        assert!(compute_polar_layout(500.0, 500.0, &zeros, &config).is_none());
        assert!(compute_polar_layout(500.0, 500.0, &negatives, &config).is_none());
    }

    #[wasm_bindgen_test]
    fn zero_dimensions_produce_no_layout() {
        let config = PolarAreaChartConfig::default();
        assert!(compute_polar_layout(0.0, 500.0, &sample_data(), &config).is_none());
        assert!(compute_polar_layout(500.0, 0.0, &sample_data(), &config).is_none());
    }

    // layout: geometry

    #[wasm_bindgen_test]
    fn layout_has_one_slice_per_point() {
        let layout = compute_polar_layout(
            500.0,
            500.0,
            &sample_data(),
            &PolarAreaChartConfig::default(),
        )
        .unwrap();
        assert_eq!(layout.slices.len(), 5);
        assert_eq!(layout.slices[0].name, "Mon");
        assert_eq!(layout.slices[4].name, "Fri");
        assert!((layout.max_value - 22.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn center_and_max_radius_match_canvas() {
        let layout = compute_polar_layout(
            500.0,
            500.0,
            &sample_data(),
            &PolarAreaChartConfig::default(),
        )
        .unwrap();
        assert!((layout.center_x - 250.0).abs() < 1e-9);
        assert!((layout.center_y - 250.0).abs() < 1e-9);
        // label_margin = 500*0.12 = 60 -> clamp 40; max_radius = 250 - 40 = 210
        assert!((layout.max_radius - 210.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn tiny_canvas_clamps_max_radius_to_floor() {
        let layout =
            compute_polar_layout(20.0, 20.0, &sample_data(), &PolarAreaChartConfig::default())
                .unwrap();
        // label_margin clamps to 20, radius = 10 - 20 = -10, clamped to 10
        assert!((layout.max_radius - 10.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn slices_are_evenly_spaced_in_angle() {
        let layout = compute_polar_layout(
            500.0,
            500.0,
            &sample_data(),
            &PolarAreaChartConfig::default(),
        )
        .unwrap();
        let slice_angle = 2.0 * PI / 5.0;
        let gap = 0.04;

        // Slice width (end - start in unwrapped form) = slice_angle - gap.
        // Check slices 2, 3, 4 (non-wrap) directly.
        for i in 2..5 {
            let start_raw = -PI / 2.0 + i as f64 * slice_angle + gap / 2.0;
            let end_raw = -PI / 2.0 + (i + 1) as f64 * slice_angle - gap / 2.0;
            let sweep = layout.slices[i].end_angle - layout.slices[i].start_angle;
            assert!((sweep - (end_raw - start_raw)).abs() < 1e-9);
        }
    }

    #[wasm_bindgen_test]
    fn first_slice_starts_just_past_twelve_oclock() {
        let layout = compute_polar_layout(
            500.0,
            500.0,
            &sample_data(),
            &PolarAreaChartConfig::default(),
        )
        .unwrap();
        let gap = 0.04;
        let expected_start = normalize_angle(-PI / 2.0 + gap / 2.0, 0.0);
        assert!((layout.slices[0].start_angle - expected_start).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn last_slice_ends_just_before_twelve_oclock() {
        let layout = compute_polar_layout(
            500.0,
            500.0,
            &sample_data(),
            &PolarAreaChartConfig::default(),
        )
        .unwrap();
        let gap = 0.04;
        let expected_end = 3.0 * PI / 2.0 - gap / 2.0;
        assert!((layout.slices[4].end_angle - expected_end).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn slice_radius_scales_as_sqrt_of_value_ratio() {
        let layout = compute_polar_layout(
            500.0,
            500.0,
            &radius_test_data(),
            &PolarAreaChartConfig::default(),
        )
        .unwrap();
        let max_radius = layout.max_radius;

        // 100/100 -> radius = max_radius
        assert!((layout.slices[0].slice_radius - max_radius).abs() < 1e-9);
        // 25/100 -> sqrt(1/4) = 0.5
        assert!((layout.slices[1].slice_radius - max_radius * 0.5).abs() < 1e-9);
        // 4/100 -> sqrt(0.04) = 0.2
        assert!((layout.slices[2].slice_radius - max_radius * 0.2).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn negative_value_becomes_zero_radius_slice() {
        let data = vec![
            DataPoint::new("A", 10.0, "#000"),
            DataPoint::new("B", -5.0, "#111"),
        ];
        let layout =
            compute_polar_layout(500.0, 500.0, &data, &PolarAreaChartConfig::default()).unwrap();
        assert!((layout.slices[1].slice_radius - 0.0).abs() < 1e-9);
    }

    // layout: grid rings

    #[wasm_bindgen_test]
    fn grid_rings_scale_linearly_to_max_value() {
        let layout = compute_polar_layout(
            500.0,
            500.0,
            &sample_data(),
            &PolarAreaChartConfig::default(),
        )
        .unwrap();
        assert_eq!(layout.grid_rings.len(), 4);

        for (i, ring) in layout.grid_rings.iter().enumerate() {
            let frac = (i + 1) as f64 / 4.0;
            assert!((ring.radius - layout.max_radius * frac).abs() < 1e-9);
            assert!((ring.value - layout.max_value * frac).abs() < 1e-9);
        }
    }

    #[wasm_bindgen_test]
    fn grid_ring_count_uses_config_with_floor_of_one() {
        let custom = PolarAreaChartConfig {
            num_grid_rings: 7,
            ..Default::default()
        };
        let layout = compute_polar_layout(500.0, 500.0, &sample_data(), &custom).unwrap();
        assert_eq!(layout.grid_rings.len(), 7);

        let zero = PolarAreaChartConfig {
            num_grid_rings: 0,
            ..Default::default()
        };
        let layout = compute_polar_layout(500.0, 500.0, &sample_data(), &zero).unwrap();
        assert_eq!(layout.grid_rings.len(), 1);
    }

    // hit testing

    #[wasm_bindgen_test]
    fn hit_testing_finds_non_wrap_slice() {
        // Slice 2 (Wed, value 7) does not wrap; angle range [~0.96, ~2.18].
        let layout = compute_polar_layout(
            500.0,
            500.0,
            &sample_data(),
            &PolarAreaChartConfig::default(),
        )
        .unwrap();
        let (x, y) = point_at(layout.center_x, layout.center_y, 1.5, 50.0);
        let found = find_slice_at(&layout.slices, x, y);
        assert_eq!(found.map(|s| s.name.as_str()), Some("Wed"));
    }

    #[wasm_bindgen_test]
    fn hit_testing_handles_wrap_slice() {
        // 3 equal slices: slice 0 (A) wraps from ~4.73 through 2π -> ~0.50.
        let layout = compute_polar_layout(
            500.0,
            500.0,
            &three_equal_slices(),
            &PolarAreaChartConfig::default(),
        )
        .unwrap();

        // angle 5.0 (before wrap) -> A
        let (x, y) = point_at(layout.center_x, layout.center_y, 5.0, 50.0);
        assert_eq!(
            find_slice_at(&layout.slices, x, y).map(|s| s.name.as_str()),
            Some("A")
        );

        // angle 0.3 (after wrap) -> A
        let (x, y) = point_at(layout.center_x, layout.center_y, 0.3, 50.0);
        assert_eq!(
            find_slice_at(&layout.slices, x, y).map(|s| s.name.as_str()),
            Some("A")
        );
    }

    #[wasm_bindgen_test]
    fn hit_testing_rejects_points_outside_radius() {
        let layout = compute_polar_layout(
            500.0,
            500.0,
            &sample_data(),
            &PolarAreaChartConfig::default(),
        )
        .unwrap();
        let (x, y) = point_at(
            layout.center_x,
            layout.center_y,
            0.0,
            layout.max_radius + 100.0,
        );
        assert!(find_slice_at(&layout.slices, x, y).is_none());
    }

    #[wasm_bindgen_test]
    fn hit_testing_no_match_inside_gap() {
        // 3 equal slices: gap between slice 1 end (~2.60) and slice 2 start (~2.64).
        let layout = compute_polar_layout(
            500.0,
            500.0,
            &three_equal_slices(),
            &PolarAreaChartConfig::default(),
        )
        .unwrap();
        let (x, y) = point_at(layout.center_x, layout.center_y, 2.62, 50.0);
        assert!(find_slice_at(&layout.slices, x, y).is_none());
    }

    // with_alpha

    #[wasm_bindgen_test]
    fn with_alpha_maps_opacity_to_hex_suffix() {
        assert_eq!(with_alpha("#4f46e5", 1.0), "#4f46e5ff");
        assert_eq!(with_alpha("#4f46e5", 0.0), "#4f46e500");
        // 0.5 * 255 = 127.5 -> rounds to 128 = 0x80
        assert_eq!(with_alpha("#4f46e5", 0.5), "#4f46e580");
        // 0.85 * 255 = 216.75 -> rounds to 217 = 0xd9
        assert_eq!(with_alpha("#4f46e5", 0.85), "#4f46e5d9");
    }

    #[wasm_bindgen_test]
    fn with_alpha_clamps_out_of_range_opacity() {
        assert_eq!(with_alpha("#000000", -0.5), "#00000000");
        assert_eq!(with_alpha("#000000", 1.5), "#000000ff");
    }

    // tooltip

    #[wasm_bindgen_test]
    fn tooltip_flips_when_it_would_overflow() {
        assert_eq!(tooltip_left(100.0, 50.0, 500.0, 10.0), 110.0);
        assert_eq!(tooltip_left(470.0, 50.0, 500.0, 10.0), 410.0);
        assert_eq!(tooltip_left(10.0, 100.0, 50.0, 10.0), 0.0);
    }

    // smoke tests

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
    fn test_draw_polar_area_chart() {
        let Some(context) = mock_context() else {
            return;
        };

        let slices = draw_polar_area_chart(
            &context,
            500.0,
            500.0,
            &sample_data(),
            &PolarAreaChartConfig::default(),
        );

        assert_eq!(slices.len(), 5);
        assert_eq!(slices[0].name, "Mon");
        assert_eq!(slices[4].name, "Fri");
    }

    #[wasm_bindgen_test]
    fn test_draw_polar_area_chart_empty() {
        let Some(context) = mock_context() else {
            return;
        };

        let slices = draw_polar_area_chart(
            &context,
            500.0,
            500.0,
            &[],
            &PolarAreaChartConfig::default(),
        );

        assert!(slices.is_empty());
    }
}
