use std::f64::consts::PI;

use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement, MouseEvent, ResizeObserver, window,
};
use yew::prelude::*;

use crate::utils::number_format::format_with_commas;

// Config

#[derive(Clone, Debug, PartialEq)]
pub struct RadarChartConfig {
    pub show_legend: bool,
    pub show_grid: bool,
    pub num_grid_rings: usize,
    pub grid_color: String,
    pub axis_color: String,
    pub label_color: String,
    pub show_points: bool,
    pub stroke_width: f64,
    pub fill_opacity: f64,
    pub max_value: Option<f64>,
}

impl Default for RadarChartConfig {
    fn default() -> Self {
        Self {
            show_legend: true,
            show_grid: true,
            num_grid_rings: 4,
            grid_color: "#e5e7eb".into(),
            axis_color: "#d1d5db".into(),
            label_color: "#6b7280".into(),
            show_points: true,
            stroke_width: 2.0,
            fill_opacity: 0.2,
            max_value: None,
        }
    }
}

// Data

#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub name: String,
    pub color: String,
}

impl Series {
    pub fn new(name: &str, color: &str) -> Self {
        Self {
            name: name.into(),
            color: color.into(),
        }
    }
}

// Props

#[derive(Clone, PartialEq, Properties)]
pub struct RadarChartProps {
    pub data: Vec<(Series, Vec<f64>)>,
    pub axes: Vec<String>,
    #[prop_or_default]
    pub config: RadarChartConfig,
}

// Layout (private; tests access via `super::*`)

#[derive(Clone, Debug, PartialEq)]
struct PointPos {
    x: f64,
    y: f64,
    axis_label: String,
    value: f64,
    series_name: String,
    series_color: String,
    series_index: usize,
    axis_index: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct AxisLabel {
    x: f64,
    y: f64,
    text: String,
    align: &'static str, // "center" | "left" | "right"
}

#[derive(Clone, Debug, PartialEq)]
struct RadarLayout {
    points: Vec<PointPos>,
    grid_radii: Vec<f64>,
    spoke_ends: Vec<(f64, f64)>,
    axis_labels: Vec<AxisLabel>,
    center_x: f64,
    center_y: f64,
    max_radius: f64,
    label_font_size: f64,
    max_value: f64,
}

fn with_alpha(hex_color: &str, opacity: f64) -> String {
    let alpha_byte = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("{}{:02x}", hex_color, alpha_byte)
}

fn axis_angle(i: usize, num_axes: usize) -> f64 {
    -PI / 2.0 + i as f64 * (2.0 * PI / num_axes as f64)
}

fn label_text_align(cos: f64) -> &'static str {
    if cos.abs() < 0.15 {
        "center"
    } else if cos > 0.0 {
        "left"
    } else {
        "right"
    }
}

fn tooltip_left(x: f64, tooltip_width: f64, canvas_width: f64, gap: f64) -> f64 {
    if x + gap + tooltip_width > canvas_width {
        (x - gap - tooltip_width).max(0.0)
    } else {
        x + gap
    }
}

fn compute_radar_layout(
    width: f64,
    height: f64,
    data: &[(Series, Vec<f64>)],
    axis_labels: &[String],
    config: &RadarChartConfig,
) -> Option<RadarLayout> {
    let num_axes = axis_labels.len();
    if num_axes < 3 || data.is_empty() || width <= 0.0 || height <= 0.0 {
        return None;
    }

    let label_margin = (height.min(width) * 0.16).clamp(30.0, 60.0);
    let center_x = width / 2.0;
    let center_y = height / 2.0;
    let max_radius = (width.min(height) / 2.0 - label_margin).max(10.0);

    let max_value = config.max_value.unwrap_or_else(|| {
        data.iter()
            .flat_map(|(_, values)| values.iter().copied())
            .fold(0.0_f64, f64::max)
            .max(f64::EPSILON)
    });

    let num_rings = config.num_grid_rings.max(1);
    let grid_radii: Vec<f64> = (1..=num_rings)
        .map(|i| max_radius * (i as f64 / num_rings as f64))
        .collect();

    let spoke_ends: Vec<(f64, f64)> = (0..num_axes)
        .map(|i| {
            let angle = axis_angle(i, num_axes);
            (
                center_x + max_radius * angle.cos(),
                center_y + max_radius * angle.sin(),
            )
        })
        .collect();

    let label_font_size = (max_radius * 0.07).clamp(9.0, 12.0);
    let axis_labels_out: Vec<AxisLabel> = axis_labels
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let angle = axis_angle(i, num_axes);
            let label_radius = max_radius + label_font_size + 6.0;
            let cos = angle.cos();
            AxisLabel {
                x: center_x + label_radius * cos,
                y: center_y + label_radius * angle.sin(),
                text: text.clone(),
                align: label_text_align(cos),
            }
        })
        .collect();

    let mut points = Vec::new();
    for (s_idx, (series, values)) in data.iter().enumerate() {
        if values.len() != num_axes {
            continue;
        }
        for (i, value) in values.iter().enumerate() {
            let angle = axis_angle(i, num_axes);
            let ratio = (value.max(0.0) / max_value).min(1.0);
            let r = max_radius * ratio;
            points.push(PointPos {
                x: center_x + r * angle.cos(),
                y: center_y + r * angle.sin(),
                axis_label: axis_labels[i].clone(),
                value: *value,
                series_name: series.name.clone(),
                series_color: series.color.clone(),
                series_index: s_idx,
                axis_index: i,
            });
        }
    }

    Some(RadarLayout {
        points,
        grid_radii,
        spoke_ends,
        axis_labels: axis_labels_out,
        center_x,
        center_y,
        max_radius,
        label_font_size,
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

fn draw_radar_chart(
    context: &CanvasRenderingContext2d,
    width: f64,
    height: f64,
    data: &[(Series, Vec<f64>)],
    axis_labels: &[String],
    config: &RadarChartConfig,
) -> Vec<PointPos> {
    let Some(layout) = compute_radar_layout(width, height, data, axis_labels, config) else {
        return vec![];
    };

    let num_axes = axis_labels.len();
    context.clear_rect(0.0, 0.0, width, height);

    // grid rings
    if config.show_grid {
        context.set_stroke_style_str(&config.grid_color);
        context.set_line_width(1.0);
        for ring_radius in &layout.grid_radii {
            context.begin_path();
            for i in 0..num_axes {
                let angle = axis_angle(i, num_axes);
                let x = layout.center_x + ring_radius * angle.cos();
                let y = layout.center_y + ring_radius * angle.sin();
                if i == 0 {
                    context.move_to(x, y);
                } else {
                    context.line_to(x, y);
                }
            }
            context.close_path();
            context.stroke();
        }
    }

    // spokes
    context.set_stroke_style_str(&config.axis_color);
    context.set_line_width(1.0);
    for (ex, ey) in &layout.spoke_ends {
        context.begin_path();
        context.move_to(layout.center_x, layout.center_y);
        context.line_to(*ex, *ey);
        context.stroke();
    }

    // axis labels
    context.set_fill_style_str(&config.label_color);
    context.set_font(&format!("{}px Arial", layout.label_font_size));
    context.set_text_baseline("middle");
    for label in &layout.axis_labels {
        context.set_text_align(label.align);
        let _ = context.fill_text(&label.text, label.x, label.y);
    }

    // series polygons + points
    for (s_idx, (series, values)) in data.iter().enumerate() {
        if values.len() != num_axes {
            continue;
        }

        let series_points: Vec<&PointPos> = layout
            .points
            .iter()
            .filter(|p| p.series_index == s_idx)
            .collect();
        if series_points.is_empty() {
            continue;
        }

        context.set_stroke_style_str(series.color.as_str());
        context.set_line_width(config.stroke_width);
        context.set_fill_style_str(&with_alpha(&series.color, config.fill_opacity));

        context.begin_path();
        for (i, p) in series_points.iter().enumerate() {
            if i == 0 {
                context.move_to(p.x, p.y);
            } else {
                context.line_to(p.x, p.y);
            }
        }
        context.close_path();
        context.fill();
        context.stroke();

        if config.show_points {
            context.set_fill_style_str(series.color.as_str());
            for p in &series_points {
                context.begin_path();
                let _ = context.arc(p.x, p.y, 3.0, 0.0, 2.0 * PI);
                context.fill();
            }
        }
    }

    layout.points
}

fn find_point_at<'a>(
    points: &'a [PointPos],
    x: f64,
    y: f64,
    hit_radius: f64,
) -> Option<&'a PointPos> {
    points.iter().find(|p| {
        let dx = x - p.x;
        let dy = y - p.y;
        (dx * dx + dy * dy).sqrt() <= hit_radius
    })
}

// Component

#[function_component]
pub fn RadarChart(props: &RadarChartProps) -> Html {
    let canvas_ref = use_node_ref();
    let tooltip_ref = use_node_ref();
    let dimensions = use_state(|| (0.0_f64, 0.0_f64));
    let point_positions = use_state(Vec::<PointPos>::new);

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

    // Effect 2: redraw on data / axes / config / dimensions change.
    {
        let canvas_ref = canvas_ref.clone();
        let point_positions = point_positions.clone();
        let data = props.data.clone();
        let axes = props.axes.clone();
        let config = props.config.clone();
        let (width, height) = *dimensions;

        use_effect_with(
            (data, axes, config, width, height),
            move |(data, axes, config, width, height)| {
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

                let points = draw_radar_chart(&context, *width, *height, data, axes, config);
                point_positions.set(points);
            },
        );
    }

    // Hover: hit-test → tooltip.
    let onmousemove = {
        let canvas_ref = canvas_ref.clone();
        let tooltip_ref = tooltip_ref.clone();
        let point_positions = point_positions.clone();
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
            let hovered = find_point_at(&point_positions, x, y, 8.0);

            if let Some(point) = hovered {
                tooltip.set_inner_html(&format!(
                    "<strong>{}</strong><br/>{}: {}",
                    point.axis_label,
                    point.series_name,
                    format_with_commas(point.value, Some(1)),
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

    // Markup mirrors the Leptos structure exactly.
    html! {
        <div style="width: 100%; height: 100%; display: flex; flex-direction: column;">
            { if props.config.show_legend {
                html! {
                    <div style="display: flex; flex-direction: row; gap: 5px; flex-wrap: wrap; margin-bottom: 4px;">
                        { for props.data.iter().map(|(series, _)| {
                            html! {
                                <div style="display: flex; flex-direction: row; align-items: center; gap: 2px;">
                                    <span style="font-size: 10px;">{ &series.name }</span>
                                    <div style={format!(
                                        "background-color: {}; width: 10px; height: 10px; display: inline-block;",
                                        series.color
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
                        line-height: 1.6;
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

    // helpers

    fn five_axes() -> Vec<String> {
        vec![
            "Speed".to_string(),
            "Power".to_string(),
            "Defense".to_string(),
            "Agility".to_string(),
            "Stamina".to_string(),
        ]
    }

    fn two_series() -> Vec<(Series, Vec<f64>)> {
        vec![
            (
                Series::new("Player A", "#4f46e5"),
                vec![80.0, 65.0, 70.0, 90.0, 60.0],
            ),
            (
                Series::new("Player B", "#e11d48"),
                vec![60.0, 85.0, 75.0, 55.0, 80.0],
            ),
        ]
    }

    // layout: edge cases

    #[wasm_bindgen_test]
    fn empty_data_produces_no_layout() {
        assert!(
            compute_radar_layout(
                500.0,
                500.0,
                &[],
                &five_axes(),
                &RadarChartConfig::default()
            )
            .is_none()
        );
    }

    #[wasm_bindgen_test]
    fn fewer_than_three_axes_produces_no_layout() {
        let data = vec![(Series::new("X", "#000"), vec![1.0, 2.0])];
        let axes = vec!["A".to_string(), "B".to_string()];
        assert!(
            compute_radar_layout(500.0, 500.0, &data, &axes, &RadarChartConfig::default())
                .is_none()
        );

        let one_axis = vec!["A".to_string()];
        let data = vec![(Series::new("X", "#000"), vec![1.0])];
        assert!(
            compute_radar_layout(500.0, 500.0, &data, &one_axis, &RadarChartConfig::default())
                .is_none()
        );
    }

    #[wasm_bindgen_test]
    fn zero_dimensions_produce_no_layout() {
        let config = RadarChartConfig::default();
        assert!(compute_radar_layout(0.0, 500.0, &two_series(), &five_axes(), &config).is_none());
        assert!(compute_radar_layout(500.0, 0.0, &two_series(), &five_axes(), &config).is_none());
    }

    // layout: geometry

    #[wasm_bindgen_test]
    fn center_and_max_radius_match_canvas() {
        let layout = compute_radar_layout(
            500.0,
            500.0,
            &two_series(),
            &five_axes(),
            &RadarChartConfig::default(),
        )
        .unwrap();
        assert!((layout.center_x - 250.0).abs() < 1e-9);
        assert!((layout.center_y - 250.0).abs() < 1e-9);
        // label_margin = min(500,500)*0.16 = 80 → clamp 60; max_radius = 250-60 = 190
        assert!((layout.max_radius - 190.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn tiny_canvas_clamps_max_radius_to_floor() {
        let layout = compute_radar_layout(
            20.0,
            20.0,
            &two_series(),
            &five_axes(),
            &RadarChartConfig::default(),
        )
        .unwrap();
        // radius = 10 - 30 = -20, clamped to 10
        assert!((layout.max_radius - 10.0).abs() < 1e-9);
    }

    // layout: max value

    #[wasm_bindgen_test]
    fn auto_max_value_from_largest_data_point() {
        let layout = compute_radar_layout(
            500.0,
            500.0,
            &two_series(),
            &five_axes(),
            &RadarChartConfig::default(),
        )
        .unwrap();
        // max value across both series is 90.0 (Player A agility)
        assert!((layout.max_value - 90.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn config_max_value_overrides_auto() {
        let config = RadarChartConfig {
            max_value: Some(100.0),
            ..Default::default()
        };
        let layout =
            compute_radar_layout(500.0, 500.0, &two_series(), &five_axes(), &config).unwrap();
        assert!((layout.max_value - 100.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn all_zero_values_fall_back_to_epsilon() {
        let data = vec![(Series::new("Z", "#000"), vec![0.0, 0.0, 0.0, 0.0, 0.0])];
        let layout = compute_radar_layout(
            500.0,
            500.0,
            &data,
            &five_axes(),
            &RadarChartConfig::default(),
        )
        .unwrap();
        assert!((layout.max_value - f64::EPSILON).abs() < 1e-30);
        // every point should be at center since ratio = 0
        for p in &layout.points {
            assert!((p.x - layout.center_x).abs() < 1e-9);
            assert!((p.y - layout.center_y).abs() < 1e-9);
        }
    }

    // layout: grid rings

    #[wasm_bindgen_test]
    fn grid_rings_scale_uniformly() {
        let layout = compute_radar_layout(
            500.0,
            500.0,
            &two_series(),
            &five_axes(),
            &RadarChartConfig::default(),
        )
        .unwrap();
        assert_eq!(layout.grid_radii.len(), 4);
        for (i, r) in layout.grid_radii.iter().enumerate() {
            let frac = (i + 1) as f64 / 4.0;
            assert!((r - layout.max_radius * frac).abs() < 1e-9);
        }
    }

    #[wasm_bindgen_test]
    fn grid_ring_count_uses_config_with_floor_of_one() {
        let custom = RadarChartConfig {
            num_grid_rings: 6,
            ..Default::default()
        };
        let layout =
            compute_radar_layout(500.0, 500.0, &two_series(), &five_axes(), &custom).unwrap();
        assert_eq!(layout.grid_radii.len(), 6);

        let zero = RadarChartConfig {
            num_grid_rings: 0,
            ..Default::default()
        };
        let layout =
            compute_radar_layout(500.0, 500.0, &two_series(), &five_axes(), &zero).unwrap();
        assert_eq!(layout.grid_radii.len(), 1);
    }

    // layout: axis angles and labels

    #[wasm_bindgen_test]
    fn first_axis_points_up_and_axes_are_evenly_spaced() {
        let num = 5;
        let a0 = axis_angle(0, num);
        assert!((a0 - (-PI / 2.0)).abs() < 1e-9);

        let step = 2.0 * PI / num as f64;
        for i in 0..num {
            assert!((axis_angle(i, num) - (a0 + i as f64 * step)).abs() < 1e-9);
        }
    }

    #[wasm_bindgen_test]
    fn label_text_align_matches_cos_bin() {
        assert_eq!(label_text_align(0.0), "center");
        assert_eq!(label_text_align(0.1), "center");
        assert_eq!(label_text_align(-0.1), "center");
        assert_eq!(label_text_align(0.9), "left");
        assert_eq!(label_text_align(-0.9), "right");
    }

    #[wasm_bindgen_test]
    fn axis_labels_placed_outside_max_radius() {
        let layout = compute_radar_layout(
            500.0,
            500.0,
            &two_series(),
            &five_axes(),
            &RadarChartConfig::default(),
        )
        .unwrap();

        assert_eq!(layout.axis_labels.len(), 5);
        for (i, label) in layout.axis_labels.iter().enumerate() {
            let angle = axis_angle(i, 5);
            let dx = label.x - layout.center_x;
            let dy = label.y - layout.center_y;
            let dist = (dx * dx + dy * dy).sqrt();
            assert!(dist > layout.max_radius);
            // And roughly along the spoke angle
            assert!((dy.atan2(dx) - angle.sin().atan2(angle.cos())).abs() < 0.2);
        }
    }

    // layout: points

    #[wasm_bindgen_test]
    fn layout_has_one_point_per_series_axis_pair() {
        let layout = compute_radar_layout(
            500.0,
            500.0,
            &two_series(),
            &five_axes(),
            &RadarChartConfig::default(),
        )
        .unwrap();
        // 2 series × 5 axes = 10 points
        assert_eq!(layout.points.len(), 10);
    }

    #[wasm_bindgen_test]
    fn point_distance_from_center_is_proportional_to_value() {
        let layout = compute_radar_layout(
            500.0,
            500.0,
            &two_series(),
            &five_axes(),
            &RadarChartConfig::default(),
        )
        .unwrap();

        // Player A speed = 80, max_value = 90 → ratio 80/90
        let p = layout
            .points
            .iter()
            .find(|p| p.series_index == 0 && p.axis_index == 0)
            .unwrap();
        let dx = p.x - layout.center_x;
        let dy = p.y - layout.center_y;
        let dist = (dx * dx + dy * dy).sqrt();
        let expected = layout.max_radius * (80.0 / 90.0);
        assert!((dist - expected).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn negative_values_clamp_to_center() {
        let data = vec![(Series::new("N", "#000"), vec![-10.0, 5.0, 5.0, 5.0, 5.0])];
        let layout = compute_radar_layout(
            500.0,
            500.0,
            &data,
            &five_axes(),
            &RadarChartConfig::default(),
        )
        .unwrap();

        let p = layout
            .points
            .iter()
            .find(|p| p.series_index == 0 && p.axis_index == 0)
            .unwrap();
        assert!((p.x - layout.center_x).abs() < 1e-9);
        assert!((p.y - layout.center_y).abs() < 1e-9);
        // Stored value is still the original (tooltip shows the truth)
        assert!((p.value - (-10.0)).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn values_above_config_max_clamp_to_outer_ring() {
        let config = RadarChartConfig {
            max_value: Some(50.0),
            ..Default::default()
        };
        let data = vec![(
            Series::new("X", "#000"),
            vec![100.0, 25.0, 25.0, 25.0, 25.0],
        )];
        let layout = compute_radar_layout(500.0, 500.0, &data, &five_axes(), &config).unwrap();

        let p = layout
            .points
            .iter()
            .find(|p| p.series_index == 0 && p.axis_index == 0)
            .unwrap();
        let dx = p.x - layout.center_x;
        let dy = p.y - layout.center_y;
        let dist = (dx * dx + dy * dy).sqrt();
        // 100 / 50 = 2.0 → clamped to 1.0 → at max_radius
        assert!((dist - layout.max_radius).abs() < 1e-9);
        // But stored value is original
        assert!((p.value - 100.0).abs() < 1e-9);
    }

    // series validation

    #[wasm_bindgen_test]
    fn series_with_wrong_point_count_is_skipped() {
        let axes = five_axes();
        let data = vec![
            (
                Series::new("Good", "#111"),
                vec![10.0, 10.0, 10.0, 10.0, 10.0],
            ),
            (Series::new("Bad", "#222"), vec![5.0, 5.0]), // wrong count
        ];
        let layout =
            compute_radar_layout(500.0, 500.0, &data, &axes, &RadarChartConfig::default()).unwrap();

        assert_eq!(layout.points.len(), 5);
        for p in &layout.points {
            assert_eq!(p.series_name, "Good");
        }
    }

    // hit testing

    #[wasm_bindgen_test]
    fn hit_testing_finds_point_within_radius() {
        let layout = compute_radar_layout(
            500.0,
            500.0,
            &two_series(),
            &five_axes(),
            &RadarChartConfig::default(),
        )
        .unwrap();

        let p = layout
            .points
            .iter()
            .find(|p| p.series_index == 0 && p.axis_index == 0)
            .unwrap();
        let found = find_point_at(&layout.points, p.x, p.y, 8.0);
        assert!(found.is_some());
        assert_eq!(found.unwrap().series_name, "Player A");
    }

    #[wasm_bindgen_test]
    fn hit_testing_rejects_point_outside_radius() {
        let layout = compute_radar_layout(
            500.0,
            500.0,
            &two_series(),
            &five_axes(),
            &RadarChartConfig::default(),
        )
        .unwrap();

        let p = layout.points[0].clone();
        let found = find_point_at(&layout.points, p.x + 100.0, p.y + 100.0, 8.0);
        assert!(found.is_none());
    }

    #[wasm_bindgen_test]
    fn hit_testing_at_boundary_is_inclusive() {
        let layout = compute_radar_layout(
            500.0,
            500.0,
            &two_series(),
            &five_axes(),
            &RadarChartConfig::default(),
        )
        .unwrap();

        let p = &layout.points[0];
        // exactly 8.0 away → hit (uses <=)
        assert!(find_point_at(&layout.points, p.x + 8.0, p.y, 8.0).is_some());
        // just past 8.0 → miss
        assert!(find_point_at(&layout.points, p.x + 8.5, p.y, 8.0).is_none());
    }

    #[wasm_bindgen_test]
    fn hit_testing_empty_points_returns_none() {
        assert!(find_point_at(&[], 100.0, 100.0, 8.0).is_none());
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
    fn test_draw_radar_chart() {
        let Some(context) = mock_context() else {
            return;
        };

        let points = draw_radar_chart(
            &context,
            500.0,
            500.0,
            &two_series(),
            &five_axes(),
            &RadarChartConfig::default(),
        );

        assert_eq!(points.len(), 10);
        assert_eq!(points[0].series_name, "Player A");
    }

    #[wasm_bindgen_test]
    fn test_draw_radar_chart_too_few_axes() {
        let Some(context) = mock_context() else {
            return;
        };

        let axes = vec!["A".to_string(), "B".to_string()];
        let data = vec![(Series::new("X", "#4f46e5"), vec![1.0, 2.0])];

        let points = draw_radar_chart(
            &context,
            500.0,
            500.0,
            &data,
            &axes,
            &RadarChartConfig::default(),
        );

        assert!(points.is_empty());
    }
}
