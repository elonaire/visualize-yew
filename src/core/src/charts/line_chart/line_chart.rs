use std::f64::consts::PI;

use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement, MouseEvent, ResizeObserver, window,
};
use yew::prelude::*;

use crate::utils::number_format::{format_int_with_commas, format_short_number, nice_ceiling};

// ============================================================================
// Config
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineCurveChartConfig {
    pub show_grid: bool,
    pub show_legend: bool,
    pub show_inflection_points: bool,
    /// Unused — prefer `show_x_axis_labels`. Kept for backward compatibility.
    pub show_x_labels: bool,
    /// Unused — prefer `show_y_axis_labels`. Kept for backward compatibility.
    pub show_y_labels: bool,
    pub show_x_axis: bool,
    pub show_y_axis: bool,
    pub show_x_axis_labels: bool,
    pub show_y_axis_labels: bool,
    pub stroke_width: i32,
    pub show_area_chart: bool,
    pub x_axis_title: String,
    pub y_axis_title: String,
}

impl Default for LineCurveChartConfig {
    fn default() -> Self {
        Self {
            show_grid: true,
            show_legend: true,
            show_inflection_points: true,
            show_x_labels: true,
            show_y_labels: true,
            show_x_axis: true,
            show_y_axis: true,
            show_x_axis_labels: true,
            show_y_axis_labels: true,
            stroke_width: 2,
            show_area_chart: false,
            x_axis_title: String::new(),
            y_axis_title: String::new(),
        }
    }
}

// ============================================================================
// Data
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataPoint {
    pub y: i32,
}

impl DataPoint {
    pub fn new(y: i32) -> Self {
        Self { y }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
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

// ============================================================================
// Props
// ============================================================================

#[derive(Clone, PartialEq, Eq, Properties)]
pub struct LineCurveChartProps {
    pub data: Vec<(Series, Vec<DataPoint>)>,
    #[prop_or_default]
    pub x: Vec<String>,
    #[prop_or_default]
    pub config: LineCurveChartConfig,
}

// ============================================================================
// Layout (pure, testable)
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
struct PointPos {
    x: f64,
    y: f64,
    label: String,
    value: i32,
    series_name: String,
    series_color: String,
    series_index: usize,
    point_index: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct GridLine {
    y: f64,
    value: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct MultilineLayout {
    point_positions: Vec<PointPos>,
    grid_lines: Vec<GridLine>,
    left_padding: f64,
    axis_padding: f64,
    point_spacing: f64,
    num_points: usize,
    #[allow(dead_code)]
    max_value: f64,
}

fn compute_multiline_layout(
    width: f64,
    height: f64,
    data: &[(Series, Vec<DataPoint>)],
    x_labels: &[String],
) -> Option<MultilineLayout> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }

    let max_raw = data
        .iter()
        .flat_map(|(_, points)| points.iter().map(|d| d.y))
        .max()?;
    let max_value = if max_raw <= 0 {
        1.0
    } else {
        nice_ceiling(max_raw as f64)
    };

    let first = data.first()?;
    let num_points = first.1.len();
    if num_points < 2 {
        return None;
    }

    let axis_padding = (height * 0.12).clamp(28.0, 50.0);
    let left_padding = (width * 0.12).clamp(35.0, 50.0);
    let available_height = height - axis_padding * 2.0;
    let point_spacing = (width - left_padding - axis_padding) / (num_points as f64 - 1.0);

    let num_grid_lines = 5;
    let step_value = max_value / num_grid_lines as f64;
    let step_height = available_height / num_grid_lines as f64;

    let grid_lines: Vec<GridLine> = (0..=num_grid_lines)
        .map(|i| GridLine {
            y: height - axis_padding - i as f64 * step_height,
            value: (i as f64 * step_value).round(),
        })
        .collect();

    let mut point_positions = Vec::new();
    for (s_idx, (series, points)) in data.iter().enumerate() {
        for (p_idx, datapoint) in points.iter().enumerate() {
            let x = left_padding + p_idx as f64 * point_spacing;
            let y = height - axis_padding - (datapoint.y as f64 / max_value) * available_height;

            point_positions.push(PointPos {
                x,
                y,
                label: x_labels.get(p_idx).cloned().unwrap_or_default(),
                value: datapoint.y,
                series_name: series.name.clone(),
                series_color: series.color.clone(),
                series_index: s_idx,
                point_index: p_idx,
            });
        }
    }

    Some(MultilineLayout {
        point_positions,
        grid_lines,
        left_padding,
        axis_padding,
        point_spacing,
        num_points,
        max_value,
    })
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

fn draw_multiline_chart(
    context: &CanvasRenderingContext2d,
    width: f64,
    height: f64,
    data: &[(Series, Vec<DataPoint>)],
    x_labels: &[String],
    config: &LineCurveChartConfig,
) -> Vec<PointPos> {
    context.clear_rect(0.0, 0.0, width, height);

    let Some(layout) = compute_multiline_layout(width, height, data, x_labels) else {
        return vec![];
    };

    let y_label_font_size = (height * 0.045).clamp(9.0, 12.0);
    let x_label_font_size = (height * 0.04).clamp(8.0, 11.0);
    let title_font_size = (height * 0.045).clamp(10.0, 13.0);

    // Axes
    if config.show_x_axis {
        context.set_stroke_style_str("#cccccc");
        context.set_line_width(1.0);
        context.begin_path();
        context.move_to(layout.left_padding, height - layout.axis_padding);
        context.line_to(width, height - layout.axis_padding);
        context.stroke();
    }

    if config.show_y_axis {
        context.set_stroke_style_str("#cccccc");
        context.set_line_width(1.0);
        context.begin_path();
        context.move_to(layout.left_padding, 0.0);
        context.line_to(layout.left_padding, height - layout.axis_padding);
        context.stroke();
    }

    // Grid + y labels
    context.set_stroke_style_str("#cccccc");
    context.set_line_width(1.0);
    context.set_fill_style_str("black");
    context.set_text_align("right");
    context.set_text_baseline("middle");
    context.set_font(&format!("{}px Arial", y_label_font_size));

    for line in &layout.grid_lines {
        if config.show_grid {
            context.begin_path();
            context.move_to(layout.left_padding, line.y);
            context.line_to(width, line.y);
            context.stroke();
        }
        if config.show_y_axis_labels {
            let _ = context.fill_text(
                &format_short_number(line.value),
                layout.left_padding - 10.0,
                line.y,
            );
        }
    }

    // Series (line + area + points)
    for (s_idx, (series, points)) in data.iter().enumerate() {
        let series_points: Vec<&PointPos> = layout
            .point_positions
            .iter()
            .filter(|p| p.series_index == s_idx)
            .collect();
        if series_points.is_empty() {
            continue;
        }

        context.set_stroke_style_str(series.color.as_str());
        context.set_line_width(config.stroke_width as f64);

        context.begin_path();
        context.move_to(series_points[0].x, series_points[0].y);
        for i in 1..series_points.len() {
            let prev = series_points[i - 1];
            let curr = series_points[i];
            let ctrl1_x = prev.x + layout.point_spacing / 3.0;
            let ctrl1_y = prev.y;
            let ctrl2_x = curr.x - layout.point_spacing / 3.0;
            let ctrl2_y = curr.y;
            context.bezier_curve_to(ctrl1_x, ctrl1_y, ctrl2_x, ctrl2_y, curr.x, curr.y);
        }
        context.stroke();

        if config.show_area_chart {
            context.line_to(
                layout.left_padding + (points.len() as f64 - 1.0) * layout.point_spacing,
                height - layout.axis_padding,
            );
            context.line_to(layout.left_padding, height - layout.axis_padding);
            context.close_path();
            let fill_color = format!("{}33", &series.color);
            context.set_fill_style_str(&fill_color);
            context.fill();
        }

        if config.show_inflection_points {
            context.set_fill_style_str(series.color.as_str());
            for point in &series_points {
                context.begin_path();
                let _ = context.arc(point.x, point.y, 3.0, 0.0, PI * 2.0);
                context.fill();
            }
        }
    }

    // X labels (rotated −45°)
    if config.show_x_axis_labels {
        context.set_fill_style_str("black");
        context.set_text_align("right");
        context.set_text_baseline("middle");
        context.set_font(&format!("{}px Arial", x_label_font_size));
        for (i, x_label) in x_labels.iter().enumerate() {
            let x = layout.left_padding + i as f64 * layout.point_spacing;
            let y = height - layout.axis_padding / 2.0;
            context.save();
            let _ = context.translate(x, y);
            let _ = context.rotate(-PI / 4.0);
            let _ = context.fill_text(x_label.as_str(), 0.0, 0.0);
            context.restore();
        }
    }

    // X axis title
    if !config.x_axis_title.is_empty() {
        context.set_text_align("center");
        context.set_font(&format!("bold {}px Arial", title_font_size));
        let _ = context.fill_text(
            &config.x_axis_title,
            (layout.left_padding + width) / 2.0,
            height - layout.axis_padding / 4.0,
        );
    }

    // Y axis title
    if !config.y_axis_title.is_empty() {
        context.set_text_align("center");
        context.set_text_baseline("middle");
        context.set_font(&format!("bold {}px Arial", title_font_size));
        context.save();
        let _ = context.rotate(-PI / 2.0);
        let _ = context.fill_text(
            &config.y_axis_title,
            -(height / 2.0),
            layout.left_padding / 4.0,
        );
        context.restore();
    }

    layout.point_positions
}

fn find_hovered_points<'a>(
    positions: &'a [PointPos],
    cursor_x: f64,
    hit_threshold: f64,
    epsilon: f64,
) -> Option<(f64, Vec<&'a PointPos>)> {
    let first = positions.first()?;

    let mut closest_x = first.x;
    let mut min_dist = (closest_x - cursor_x).abs();
    for p in positions {
        let d = (p.x - cursor_x).abs();
        if d < min_dist {
            min_dist = d;
            closest_x = p.x;
        }
    }

    if min_dist > hit_threshold {
        return None;
    }

    let matched: Vec<&PointPos> = positions
        .iter()
        .filter(|p| (p.x - closest_x).abs() < epsilon)
        .collect();

    if matched.is_empty() {
        None
    } else {
        Some((closest_x, matched))
    }
}

fn tooltip_left(x: f64, tooltip_width: f64, canvas_width: f64, gap: f64) -> f64 {
    if x + gap + tooltip_width > canvas_width {
        (x - gap - tooltip_width).max(0.0)
    } else {
        x + gap
    }
}

// ============================================================================
// Component
// ============================================================================

#[function_component]
pub fn LineCurveChart(props: &LineCurveChartProps) -> Html {
    let canvas_ref = use_node_ref();
    let tooltip_ref = use_node_ref();
    let crosshair_ref = use_node_ref();
    let container_ref = use_node_ref();
    let dimensions = use_state(|| (0.0_f64, 0.0_f64));
    let layout_state = use_state(|| None::<MultilineLayout>);

    // Effect 1: ResizeObserver on the canvas parent, keep `dimensions` current.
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

    // Effect 2: redraw when data, x labels, config, or dimensions change.
    // Stores the resulting point positions for hit-testing.
    {
        let canvas_ref = canvas_ref.clone();
        let layout_state = layout_state.clone();
        let data = props.data.clone();
        let x_labels = props.x.clone();
        let config = props.config.clone();
        let (width, height) = *dimensions;

        use_effect_with(
            (data, x_labels, config, width, height),
            move |(data, x_labels, config, width, height)| {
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

                let positions =
                    draw_multiline_chart(&context, *width, *height, data, x_labels, config);
                layout_state.set(Some(MultilineLayout {
                    point_positions: positions,
                    grid_lines: vec![],
                    left_padding: 0.0,
                    axis_padding: 0.0,
                    point_spacing: 0.0,
                    num_points: 0,
                    max_value: 0.0,
                }));
            },
        );
    }

    // Hover: crosshair + tooltip.
    let onmousemove = {
        let canvas_ref = canvas_ref.clone();
        let tooltip_ref = tooltip_ref.clone();
        let crosshair_ref = crosshair_ref.clone();
        let layout_state = layout_state.clone();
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

            let tooltip_style = tooltip.style();
            let crosshair_style = crosshair.style();

            let hovered = (*layout_state)
                .as_ref()
                .and_then(|layout| find_hovered_points(&layout.point_positions, x, 40.0, 0.5));

            let Some((closest_x, matched)) = hovered else {
                let _ = tooltip_style.set_property("display", "none");
                let _ = crosshair_style.set_property("display", "none");
                return;
            };

            // crosshair
            let _ = crosshair_style.set_property("display", "block");
            let _ = crosshair_style.set_property("left", &format!("{}px", closest_x));
            let _ =
                crosshair_style.set_property("height", &format!("{}px", canvas.client_height()));

            // tooltip content
            let label_point = matched[0];
            let mut html = format!("<strong>{}</strong>", label_point.label);
            for p in &matched {
                html.push_str(&format!(
                    "<br/><span style=\"color:{}\">●</span> {}: {}",
                    p.series_color,
                    p.series_name,
                    format_int_with_commas(p.value as i64),
                ));
            }

            let _ = tooltip_style.set_property("display", "block");
            tooltip.set_inner_html(&html);

            let tooltip_width = tooltip.offset_width() as f64;
            let canvas_width = canvas.client_width() as f64;
            // NOTE: gap 12.0 / top offset -10.0 differ from other charts (10.0 / -28.0).
            let left = tooltip_left(closest_x, tooltip_width, canvas_width, 12.0);
            let _ = tooltip_style.set_property("left", &format!("{}px", left));
            let _ = tooltip_style.set_property("top", &format!("{}px", y - 10.0));
        })
    };

    let onmouseleave = {
        let tooltip_ref = tooltip_ref.clone();
        let crosshair_ref = crosshair_ref.clone();
        Callback::from(move |_: MouseEvent| {
            if let Some(tooltip) = tooltip_ref.cast::<HtmlElement>() {
                let _ = tooltip.style().set_property("display", "none");
            }
            if let Some(crosshair) = crosshair_ref.cast::<HtmlElement>() {
                let _ = crosshair.style().set_property("display", "none");
            }
        })
    };

    // Markup mirrors the Leptos structure exactly.
    html! {
        <div style="width: 100%;">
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
            <div ref={container_ref} style="position: relative;">
                <canvas
                    ref={canvas_ref}
                    style="width: 100%; height: 100%;"
                    onmousemove={onmousemove}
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
                        line-height: 1.6;
                        pointer-events: none;
                        white-space: nowrap;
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

    fn sample_data() -> Vec<(Series, Vec<DataPoint>)> {
        vec![
            (
                Series::new("Dataset 1", "#ff0000"),
                vec![
                    DataPoint::new(10),
                    DataPoint::new(20),
                    DataPoint::new(15),
                    DataPoint::new(40),
                    DataPoint::new(30),
                ],
            ),
            (
                Series::new("Dataset 2", "#00ff00"),
                vec![
                    DataPoint::new(50),
                    DataPoint::new(40),
                    DataPoint::new(30),
                    DataPoint::new(35),
                    DataPoint::new(20),
                ],
            ),
        ]
    }

    fn sample_x() -> Vec<String> {
        vec!["0", "1", "2", "3", "4"]
            .into_iter()
            .map(|s| s.to_string())
            .collect()
    }

    // ---------- compute_multiline_layout ----------

    #[wasm_bindgen_test]
    fn layout_returns_none_on_empty_data() {
        assert!(compute_multiline_layout(800.0, 600.0, &[], &[]).is_none());
    }

    #[wasm_bindgen_test]
    fn layout_returns_none_on_zero_dimensions() {
        let data = sample_data();
        assert!(compute_multiline_layout(0.0, 600.0, &data, &sample_x()).is_none());
        assert!(compute_multiline_layout(800.0, 0.0, &data, &sample_x()).is_none());
    }

    #[wasm_bindgen_test]
    fn layout_returns_none_when_single_point() {
        let data = vec![(Series::new("S", "#f00"), vec![DataPoint::new(10)])];
        assert!(compute_multiline_layout(800.0, 600.0, &data, &["0".into()]).is_none());
    }

    #[wasm_bindgen_test]
    fn layout_produces_one_position_per_point() {
        let data = sample_data();
        let layout = compute_multiline_layout(800.0, 600.0, &data, &sample_x()).unwrap();
        // 2 series × 5 points = 10 positions
        assert_eq!(layout.point_positions.len(), 10);
        assert_eq!(layout.num_points, 5);
    }

    #[wasm_bindgen_test]
    fn layout_zero_values_are_safe() {
        let data = vec![(
            Series::new("S", "#f00"),
            vec![DataPoint::new(0), DataPoint::new(0)],
        )];
        let layout = compute_multiline_layout(800.0, 600.0, &data, &["a".into(), "b".into()]);
        // max_value floored to 1.0 → no division by zero
        assert!(layout.is_some());
    }

    #[wasm_bindgen_test]
    fn layout_grid_lines_span_the_sweep() {
        let data = sample_data();
        let layout = compute_multiline_layout(800.0, 600.0, &data, &sample_x()).unwrap();
        // 5 steps + baseline = 6 lines
        assert_eq!(layout.grid_lines.len(), 6);
        // Bottom line sits at height - axis_padding
        let bottom = layout.grid_lines.last().unwrap();
        assert!((bottom.y - (600.0 - layout.axis_padding)).abs() < 1e-9);
    }

    // ---------- find_hovered_points ----------

    fn three_point_layout() -> Vec<PointPos> {
        vec![
            PointPos {
                x: 100.0,
                y: 200.0,
                label: "A".into(),
                value: 10,
                series_name: "S1".into(),
                series_color: "#f00".into(),
                series_index: 0,
                point_index: 0,
            },
            PointPos {
                x: 200.0,
                y: 150.0,
                label: "B".into(),
                value: 20,
                series_name: "S1".into(),
                series_color: "#f00".into(),
                series_index: 0,
                point_index: 1,
            },
            PointPos {
                x: 100.0,
                y: 180.0,
                label: "A".into(),
                value: 15,
                series_name: "S2".into(),
                series_color: "#0f0".into(),
                series_index: 1,
                point_index: 0,
            },
            PointPos {
                x: 200.0,
                y: 130.0,
                label: "B".into(),
                value: 25,
                series_name: "S2".into(),
                series_color: "#0f0".into(),
                series_index: 1,
                point_index: 1,
            },
        ]
    }

    #[wasm_bindgen_test]
    fn find_hovered_returns_nearest_x_group() {
        let positions = three_point_layout();
        let (cx, matched) = find_hovered_points(&positions, 110.0, 40.0, 0.5).unwrap();
        assert!((cx - 100.0).abs() < 1e-9);
        assert_eq!(matched.len(), 2);
        assert_eq!(matched[0].series_name, "S1");
        assert_eq!(matched[1].series_name, "S2");
    }

    #[wasm_bindgen_test]
    fn find_hovered_returns_none_when_far() {
        let positions = three_point_layout();
        assert!(find_hovered_points(&positions, 500.0, 40.0, 0.5).is_none());
    }

    #[wasm_bindgen_test]
    fn find_hovered_returns_none_for_empty() {
        assert!(find_hovered_points(&[], 0.0, 40.0, 0.5).is_none());
    }

    // ---------- tooltip_left ----------

    #[wasm_bindgen_test]
    fn tooltip_left_does_not_flip_when_it_fits() {
        assert!((tooltip_left(50.0, 80.0, 500.0, 12.0) - 62.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn tooltip_left_flips_when_overflowing() {
        assert!((tooltip_left(450.0, 80.0, 500.0, 12.0) - 358.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn tooltip_left_clamps_to_zero_when_very_wide() {
        assert!((tooltip_left(10.0, 600.0, 500.0, 12.0)).abs() < 1e-9);
    }

    // ---------- config defaults ----------

    #[wasm_bindgen_test]
    fn config_default_matches_leptos_defaults() {
        let c = LineCurveChartConfig::default();
        assert!(c.show_grid);
        assert!(c.show_legend);
        assert!(c.show_inflection_points);
        assert!(c.show_x_axis);
        assert!(c.show_y_axis);
        assert!(c.show_x_axis_labels);
        assert!(c.show_y_axis_labels);
        assert_eq!(c.stroke_width, 2);
        assert!(!c.show_area_chart);
        assert!(c.x_axis_title.is_empty());
        assert!(c.y_axis_title.is_empty());
    }

    // ---------- smoke tests ----------

    #[wasm_bindgen_test]
    fn draw_returns_positions_for_hover() {
        let Some(context) = mock_context() else {
            return;
        };
        let positions = draw_multiline_chart(
            &context,
            800.0,
            600.0,
            &sample_data(),
            &sample_x(),
            &LineCurveChartConfig::default(),
        );
        assert_eq!(positions.len(), 10);
    }

    #[wasm_bindgen_test]
    fn draw_with_empty_data_returns_empty() {
        let Some(context) = mock_context() else {
            return;
        };
        let positions = draw_multiline_chart(
            &context,
            800.0,
            600.0,
            &[],
            &[],
            &LineCurveChartConfig::default(),
        );
        assert!(positions.is_empty());
    }

    #[wasm_bindgen_test]
    fn draw_with_area_and_titles_does_not_panic() {
        let Some(context) = mock_context() else {
            return;
        };
        let config = LineCurveChartConfig {
            show_area_chart: true,
            x_axis_title: "Day".into(),
            y_axis_title: "USD".into(),
            ..Default::default()
        };
        let _ = draw_multiline_chart(&context, 800.0, 600.0, &sample_data(), &sample_x(), &config);
    }

    #[wasm_bindgen_test]
    fn draw_does_not_panic_on_tiny_canvas() {
        let Some(context) = mock_context() else {
            return;
        };
        let _ = draw_multiline_chart(
            &context,
            60.0,
            40.0,
            &sample_data(),
            &sample_x(),
            &LineCurveChartConfig::default(),
        );
    }
}
