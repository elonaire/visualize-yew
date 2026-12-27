use std::f64::consts::PI;

use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ResizeObserver, window};
use yew::prelude::*;

use crate::utils::number_format::format_int_with_commas;

// Config

#[derive(Clone, Debug, PartialEq)]
pub struct GaugeZone {
    pub from: f64,
    pub to: f64,
    pub color: String,
    pub label: Option<String>,
}

impl GaugeZone {
    pub fn new(from: f64, to: f64, color: &str, label: &str) -> Self {
        Self {
            from,
            to,
            color: color.into(),
            label: Some(label.into()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GaugeChartConfig {
    pub min: f64,
    pub max: f64,
    pub sweep_degrees: f64,
    pub zones: Vec<GaugeZone>,
    pub zone_gap_degrees: f64,
    pub track_color: String,
    pub progress_color: String,
    /// Thickness of the thin outer zone track.
    pub track_thickness: f64,
    /// Thickness of the thick inner progress arc.
    pub progress_thickness: f64,
    /// Radial gap between the outer track and the inner progress arc.
    pub track_gap: f64,
    pub show_value: bool,
    pub value_color: Option<String>,
    pub unit: String,
    pub label: String,
}

impl Default for GaugeChartConfig {
    fn default() -> Self {
        Self {
            min: 0.0,
            max: 100.0,
            sweep_degrees: 270.0,
            zones: vec![],
            zone_gap_degrees: 0.5,
            track_color: "#e5e7eb".into(),
            progress_color: "#4f46e5".into(),
            track_thickness: 8.0,
            progress_thickness: 24.0,
            track_gap: 6.0,
            show_value: true,
            value_color: None,
            unit: String::new(),
            label: String::new(),
        }
    }
}

// Props

#[derive(Clone, PartialEq, Properties)]
pub struct GaugeChartProps {
    pub value: f64,
    #[prop_or_default]
    pub config: GaugeChartConfig,
}

// Layout (pure, testable)

#[derive(Clone, Debug, PartialEq)]
struct ZoneArc {
    start_angle: f64,
    end_angle: f64,
    is_first: bool,
    is_last: bool,
    color: String,
}

#[derive(Clone, Debug, PartialEq)]
struct GaugeLayout {
    start_angle: f64,
    end_angle: f64,
    value_angle: f64,
    center_x: f64,
    center_y: f64,
    track_radius: f64,
    progress_radius: f64,
    value_font_size: f64,
    label_font_size: f64,
    value_text: String,
    zone_arcs: Vec<ZoneArc>,
    use_zone_style: bool,
    active_color: String,
    display_label: Option<String>,
}

fn value_to_angle(value: f64, min: f64, max: f64, start_angle: f64, end_angle: f64) -> f64 {
    let range = (max - min).max(f64::EPSILON);
    let ratio = ((value - min) / range).clamp(0.0, 1.0);
    start_angle + ratio * (end_angle - start_angle)
}

fn find_active_zone(value: f64, zones: &[GaugeZone]) -> Option<&GaugeZone> {
    zones.iter().find(|z| value >= z.from && value <= z.to)
}

fn angle_extent(start: f64, end: f64) -> (f64, f64, f64, f64) {
    let samples = 180;
    let mut min_cos = start.cos().min(end.cos());
    let mut max_cos = start.cos().max(end.cos());
    let mut min_sin = start.sin().min(end.sin());
    let mut max_sin = start.sin().max(end.sin());

    for i in 0..=samples {
        let t = start + (end - start) * (i as f64 / samples as f64);
        min_cos = min_cos.min(t.cos());
        max_cos = max_cos.max(t.cos());
        min_sin = min_sin.min(t.sin());
        max_sin = max_sin.max(t.sin());
    }

    (min_cos, max_cos, min_sin, max_sin)
}

fn compute_zone_arcs(config: &GaugeChartConfig, start_angle: f64, end_angle: f64) -> Vec<ZoneArc> {
    let gap = config.zone_gap_degrees.to_radians();
    let zone_count = config.zones.len();
    let mut result = Vec::new();

    for (i, zone) in config.zones.iter().enumerate() {
        let from = zone.from.clamp(config.min, config.max);
        let to = zone.to.clamp(config.min, config.max);
        if to <= from {
            continue;
        }

        let is_first = i == 0;
        let is_last = i == zone_count - 1;

        let zone_start_raw = value_to_angle(from, config.min, config.max, start_angle, end_angle);
        let zone_end_raw = value_to_angle(to, config.min, config.max, start_angle, end_angle);

        let zone_start = if is_first {
            zone_start_raw
        } else {
            zone_start_raw + gap / 2.0
        };
        let zone_end = if is_last {
            zone_end_raw
        } else {
            zone_end_raw - gap / 2.0
        };

        if zone_end <= zone_start {
            continue;
        }

        result.push(ZoneArc {
            start_angle: zone_start,
            end_angle: zone_end,
            is_first,
            is_last,
            color: zone.color.clone(),
        });
    }

    result
}

fn compute_gauge_layout(
    width: f64,
    height: f64,
    value: f64,
    config: &GaugeChartConfig,
) -> Option<GaugeLayout> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }

    let clamped_value = value.clamp(config.min, config.max);

    let mid_angle = 3.0 * PI / 2.0;
    let half_sweep = config.sweep_degrees.to_radians() / 2.0;
    let start_angle = mid_angle - half_sweep;
    let end_angle = mid_angle + half_sweep;

    let label_margin = 26.0;

    let (min_cos, max_cos, min_sin, max_sin) = angle_extent(start_angle, end_angle);

    let radius_from_width = (width - label_margin * 2.0) / (max_cos - min_cos).max(0.01);
    let radius_from_height = (height - label_margin * 2.0) / (max_sin - min_sin).max(0.01);
    let radius = radius_from_width.min(radius_from_height).max(10.0);

    let center_x = width / 2.0;
    let center_y = label_margin - radius * min_sin;

    let track_radius = (radius - config.track_thickness / 2.0).max(1.0);

    let progress_radius = (track_radius
        - config.track_thickness / 2.0
        - config.track_gap
        - config.progress_thickness / 2.0)
        .max(1.0);

    let inner_radius = (progress_radius - config.progress_thickness / 2.0).max(1.0);

    let value_angle = value_to_angle(
        clamped_value,
        config.min,
        config.max,
        start_angle,
        end_angle,
    );

    let value_text = if config.unit.is_empty() {
        format_int_with_commas(clamped_value.round() as i64)
    } else {
        format!(
            "{} {}",
            format_int_with_commas(clamped_value.round() as i64),
            config.unit
        )
    };

    let char_count = value_text.chars().count().max(1) as f64;
    let max_font_by_width = (2.0 * inner_radius * 0.85) / (char_count * 0.58);
    let value_font_size = max_font_by_width.min(inner_radius * 0.6).clamp(12.0, 96.0);
    let label_font_size = (value_font_size * 0.32).clamp(9.0, 22.0);

    let zone_arcs = compute_zone_arcs(config, start_angle, end_angle);
    let use_zone_style = !config.zones.is_empty();

    let active_zone = find_active_zone(clamped_value, &config.zones);
    let active_color = active_zone
        .map(|z| z.color.clone())
        .or_else(|| config.value_color.clone())
        .unwrap_or_else(|| config.progress_color.clone());

    let display_label = if !config.label.is_empty() {
        Some(config.label.clone())
    } else {
        active_zone.and_then(|z| z.label.clone())
    };

    Some(GaugeLayout {
        start_angle,
        end_angle,
        value_angle,
        center_x,
        center_y,
        track_radius,
        progress_radius,
        value_font_size,
        label_font_size,
        value_text,
        zone_arcs,
        use_zone_style,
        active_color,
        display_label,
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

fn draw_gauge_chart(
    context: &CanvasRenderingContext2d,
    width: f64,
    height: f64,
    value: f64,
    config: &GaugeChartConfig,
) {
    let Some(layout) = compute_gauge_layout(width, height, value, config) else {
        return;
    };

    context.clear_rect(0.0, 0.0, width, height);

    // 1. Outer zone track (thin, all zones visible)
    if layout.use_zone_style {
        context.set_line_width(config.track_thickness);
        let cap_angle = 0.001;
        for arc in &layout.zone_arcs {
            context.set_stroke_style_str(&arc.color);
            context.set_line_cap("butt");
            context.begin_path();
            let _ = context.arc(
                layout.center_x,
                layout.center_y,
                layout.track_radius,
                arc.start_angle,
                arc.end_angle,
            );
            context.stroke();

            if arc.is_first {
                context.set_line_cap("round");
                context.begin_path();
                let _ = context.arc(
                    layout.center_x,
                    layout.center_y,
                    layout.track_radius,
                    arc.start_angle,
                    arc.start_angle + cap_angle,
                );
                context.stroke();
            }

            if arc.is_last {
                context.set_line_cap("round");
                context.begin_path();
                let _ = context.arc(
                    layout.center_x,
                    layout.center_y,
                    layout.track_radius,
                    arc.end_angle - cap_angle,
                    arc.end_angle,
                );
                context.stroke();
            }
        }
    } else {
        context.set_line_width(config.track_thickness);
        context.set_line_cap("round");
        context.set_stroke_style_str(&config.track_color);
        context.begin_path();
        let _ = context.arc(
            layout.center_x,
            layout.center_y,
            layout.track_radius,
            layout.start_angle,
            layout.end_angle,
        );
        context.stroke();
    }

    // 2. Inner progress arc (thick, colored by active zone)
    if layout.value_angle > layout.start_angle + 0.0001 {
        context.set_line_width(config.progress_thickness);
        context.set_line_cap("round");
        context.set_stroke_style_str(&layout.active_color);
        context.begin_path();
        let _ = context.arc(
            layout.center_x,
            layout.center_y,
            layout.progress_radius,
            layout.start_angle,
            layout.value_angle,
        );
        context.stroke();
    }

    // 3. Value + label inside the inner circle
    if config.show_value {
        context.set_text_align("center");
        context.set_text_baseline("middle");

        let (value_y, label_y) = if layout.display_label.is_some() {
            let gap = 4.0;
            let block_h = layout.value_font_size + gap + layout.label_font_size;
            let top = layout.center_y - block_h / 2.0;
            (
                top + layout.value_font_size / 2.0,
                top + layout.value_font_size + gap + layout.label_font_size / 2.0,
            )
        } else {
            (layout.center_y, layout.center_y)
        };

        context.set_fill_style_str(&layout.active_color);
        context.set_font(&format!("bold {}px Arial", layout.value_font_size));
        let _ = context.fill_text(&layout.value_text, layout.center_x, value_y);

        if let Some(label) = &layout.display_label {
            context.set_font(&format!("{}px Arial", layout.label_font_size));
            let _ = context.fill_text(label, layout.center_x, label_y);
        }
    }
}

// Component

#[function_component]
pub fn GaugeChart(props: &GaugeChartProps) -> Html {
    let canvas_ref = use_node_ref();
    let dimensions = use_state(|| (0.0_f64, 0.0_f64));

    // Effect 1: observe the canvas parent, keep `dimensions` current.
    // Gauge height ratio is 0.75 (not 0.6 / 0.8 used by other charts).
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
                        dims_cb.set((w, w * 0.75));
                    }
                }
            });

            let cb_fn: &js_sys::Function = closure.as_ref().unchecked_ref();
            let Ok(observer) = ResizeObserver::new(cb_fn) else {
                return empty_cleanup;
            };
            observer.observe(&parent);

            // Initial size — the observer only fires on *changes*.
            let w = parent.client_width() as f64;
            dimensions.set((w, w * 0.75));

            Box::new(move || {
                observer.disconnect();
                drop(closure);
            })
        });
    }

    // Effect 2: redraw when value, config, or dimensions change.
    {
        let canvas_ref = canvas_ref.clone();
        let value = props.value;
        let config = props.config.clone();
        let (width, height) = *dimensions;

        use_effect_with(
            (value, config, width, height),
            move |(value, config, width, height)| {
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

                draw_gauge_chart(&context, *width, *height, *value, config);
            },
        );
    }

    html! {
        <div style="width: 100%;">
            <canvas ref={canvas_ref} style="width: 100%; height: 100%;" />
        </div>
    }
}

// Tests

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    // value_to_angle

    #[wasm_bindgen_test]
    fn value_to_angle_endpoints() {
        let start = -PI / 2.0;
        let end = PI / 2.0;
        assert!((value_to_angle(0.0, 0.0, 100.0, start, end) - start).abs() < 1e-9);
        assert!((value_to_angle(50.0, 0.0, 100.0, start, end)).abs() < 1e-9);
        assert!((value_to_angle(100.0, 0.0, 100.0, start, end) - end).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn value_to_angle_clamps_outside_range() {
        let start = -PI / 2.0;
        let end = PI / 2.0;
        assert!((value_to_angle(-50.0, 0.0, 100.0, start, end) - start).abs() < 1e-9);
        assert!((value_to_angle(200.0, 0.0, 100.0, start, end) - end).abs() < 1e-9);
    }

    // find_active_zone

    #[wasm_bindgen_test]
    fn find_active_zone_boundaries_are_inclusive() {
        let zones = vec![
            GaugeZone::new(0.0, 50.0, "#red", "LOW"),
            GaugeZone::new(50.0, 100.0, "#blue", "HIGH"),
        ];
        assert_eq!(
            find_active_zone(50.0, &zones).map(|z| z.label.as_deref()),
            Some(Some("LOW"))
        );
        assert_eq!(
            find_active_zone(0.0, &zones).map(|z| z.label.as_deref()),
            Some(Some("LOW"))
        );
        assert_eq!(
            find_active_zone(100.0, &zones).map(|z| z.label.as_deref()),
            Some(Some("HIGH"))
        );
    }

    #[wasm_bindgen_test]
    fn find_active_zone_returns_none_when_no_match() {
        let zones = vec![GaugeZone::new(10.0, 50.0, "#red", "LOW")];
        assert!(find_active_zone(5.0, &zones).is_none());
        assert!(find_active_zone(60.0, &zones).is_none());
        assert!(find_active_zone(50.0, &[]).is_none());
    }

    // angle_extent

    #[wasm_bindgen_test]
    fn angle_extent_covers_full_circle() {
        let (min_cos, max_cos, min_sin, max_sin) = angle_extent(0.0, 2.0 * PI);
        assert!((min_cos - (-1.0)).abs() < 1e-9);
        assert!((max_cos - 1.0).abs() < 1e-9);
        assert!((min_sin - (-1.0)).abs() < 1e-9);
        assert!((max_sin - 1.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn angle_extent_covers_270_sweep() {
        let start = 3.0 * PI / 4.0;
        let end = 9.0 * PI / 4.0;
        let (min_cos, max_cos, min_sin, max_sin) = angle_extent(start, end);
        assert!((min_cos - (-1.0)).abs() < 1e-9);
        assert!((max_cos - 1.0).abs() < 1e-9);
        assert!((min_sin - (-1.0)).abs() < 1e-9);
        assert!((max_sin - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn angle_extent_for_upper_hemisphere() {
        let (min_cos, max_cos, min_sin, max_sin) = angle_extent(0.0, PI);
        assert!((min_cos - (-1.0)).abs() < 1e-9);
        assert!((max_cos - 1.0).abs() < 1e-9);
        assert!((min_sin - 0.0).abs() < 1e-9);
        assert!((max_sin - 1.0).abs() < 1e-9);
    }

    // layout: progress arc angle

    #[wasm_bindgen_test]
    fn layout_value_angle_tracks_min_mid_max() {
        let config = GaugeChartConfig::default();
        let min = compute_gauge_layout(500.0, 375.0, 0.0, &config).unwrap();
        let mid = compute_gauge_layout(500.0, 375.0, 50.0, &config).unwrap();
        let max = compute_gauge_layout(500.0, 375.0, 100.0, &config).unwrap();

        assert!((min.value_angle - min.start_angle).abs() < 1e-9);
        let half = (mid.start_angle + mid.end_angle) / 2.0;
        assert!((mid.value_angle - half).abs() < 1e-9);
        assert!((max.value_angle - max.end_angle).abs() < 1e-9);
    }

    // layout: track / progress radii

    #[wasm_bindgen_test]
    fn layout_track_and_progress_radii_are_ordered() {
        let config = GaugeChartConfig::default();
        let layout = compute_gauge_layout(500.0, 375.0, 50.0, &config).unwrap();

        assert!(layout.track_radius > layout.progress_radius);
        assert!(layout.progress_radius > 0.0);

        let expected_diff =
            config.track_thickness / 2.0 + config.track_gap + config.progress_thickness / 2.0;
        assert!((layout.track_radius - layout.progress_radius - expected_diff).abs() < 1e-9);
    }

    // layout: sizing and clamping

    #[wasm_bindgen_test]
    fn layout_centers_chart_horizontally() {
        let config = GaugeChartConfig::default();
        let layout = compute_gauge_layout(500.0, 375.0, 50.0, &config).unwrap();
        assert!((layout.center_x - 250.0).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn layout_clamps_value_outside_range() {
        let config = GaugeChartConfig::default();
        let below = compute_gauge_layout(500.0, 375.0, -50.0, &config).unwrap();
        let above = compute_gauge_layout(500.0, 375.0, 200.0, &config).unwrap();

        assert!((below.value_angle - below.start_angle).abs() < 1e-9);
        assert!((above.value_angle - above.end_angle).abs() < 1e-9);

        assert_eq!(below.value_text, "0");
        assert_eq!(above.value_text, "100");
    }

    #[wasm_bindgen_test]
    fn layout_tiny_canvas_respects_radius_floor() {
        let config = GaugeChartConfig::default();
        let layout = compute_gauge_layout(50.0, 40.0, 50.0, &config).unwrap();

        let expected_track = (10.0 - config.track_thickness / 2.0).max(1.0);
        assert!((layout.track_radius - expected_track).abs() < 1e-9);
        assert!(layout.progress_radius >= 1.0 - 1e-9);
    }

    #[wasm_bindgen_test]
    fn layout_returns_none_for_zero_dimensions() {
        let config = GaugeChartConfig::default();
        assert!(compute_gauge_layout(0.0, 375.0, 50.0, &config).is_none());
        assert!(compute_gauge_layout(500.0, 0.0, 50.0, &config).is_none());
        assert!(compute_gauge_layout(-1.0, -1.0, 50.0, &config).is_none());
    }

    // layout: value text formatting

    #[wasm_bindgen_test]
    fn layout_value_text_without_unit() {
        let config = GaugeChartConfig::default();
        let layout = compute_gauge_layout(500.0, 375.0, 42.0, &config).unwrap();
        assert_eq!(layout.value_text, "42");
    }

    #[wasm_bindgen_test]
    fn layout_value_text_with_unit() {
        let config = GaugeChartConfig {
            min: 0.0,
            max: 5000.0,
            unit: "KES".to_string(),
            ..Default::default()
        };
        let layout = compute_gauge_layout(500.0, 375.0, 3730.0, &config).unwrap();
        assert_eq!(layout.value_text, "3,730 KES");
    }

    // layout: style selection

    #[wasm_bindgen_test]
    fn layout_uses_progress_style_when_zones_empty() {
        let config = GaugeChartConfig::default();
        let layout = compute_gauge_layout(500.0, 375.0, 50.0, &config).unwrap();
        assert!(layout.zone_arcs.is_empty());
        assert!(!layout.use_zone_style);
    }

    #[wasm_bindgen_test]
    fn layout_uses_zone_style_when_zones_configured() {
        let config = credit_score_config();
        let layout = compute_gauge_layout(500.0, 375.0, 700.0, &config).unwrap();
        assert_eq!(layout.zone_arcs.len(), 5);
        assert!(layout.use_zone_style);
    }

    // active color resolution

    #[wasm_bindgen_test]
    fn active_color_prefers_zone_color_over_value_color() {
        let config = GaugeChartConfig {
            zones: vec![GaugeZone::new(0.0, 50.0, "#zone", "LOW")],
            value_color: Some("#override".to_string()),
            progress_color: "#progress".to_string(),
            ..Default::default()
        };
        let layout = compute_gauge_layout(500.0, 375.0, 25.0, &config).unwrap();
        assert_eq!(layout.active_color, "#zone");
    }

    #[wasm_bindgen_test]
    fn active_color_falls_back_to_value_color_without_zone() {
        let config = GaugeChartConfig {
            zones: vec![GaugeZone::new(0.0, 50.0, "#zone", "LOW")],
            value_color: Some("#override".to_string()),
            progress_color: "#progress".to_string(),
            ..Default::default()
        };
        let layout = compute_gauge_layout(500.0, 375.0, 75.0, &config).unwrap();
        assert_eq!(layout.active_color, "#override");
    }

    #[wasm_bindgen_test]
    fn active_color_falls_back_to_progress_color() {
        let config = GaugeChartConfig {
            progress_color: "#progress".to_string(),
            ..Default::default()
        };
        let layout = compute_gauge_layout(500.0, 375.0, 50.0, &config).unwrap();
        assert_eq!(layout.active_color, "#progress");
    }

    // display label resolution

    #[wasm_bindgen_test]
    fn display_label_resolution() {
        let with_config = GaugeChartConfig {
            zones: vec![GaugeZone::new(0.0, 100.0, "#c", "ZONE")],
            label: "CONFIG".to_string(),
            ..Default::default()
        };
        let layout = compute_gauge_layout(500.0, 375.0, 50.0, &with_config).unwrap();
        assert_eq!(layout.display_label.as_deref(), Some("CONFIG"));

        let zone_only = GaugeChartConfig {
            zones: vec![GaugeZone::new(0.0, 100.0, "#c", "ZONE")],
            ..Default::default()
        };
        let layout = compute_gauge_layout(500.0, 375.0, 50.0, &zone_only).unwrap();
        assert_eq!(layout.display_label.as_deref(), Some("ZONE"));

        let default = GaugeChartConfig::default();
        let layout = compute_gauge_layout(500.0, 375.0, 50.0, &default).unwrap();
        assert!(layout.display_label.is_none());
    }

    // zone arcs

    #[wasm_bindgen_test]
    fn zone_arcs_apply_half_gap_to_interior_edges() {
        let config = GaugeChartConfig {
            min: 0.0,
            max: 100.0,
            zone_gap_degrees: 2.0,
            zones: vec![
                GaugeZone::new(0.0, 33.0, "#a", "A"),
                GaugeZone::new(33.0, 66.0, "#b", "B"),
                GaugeZone::new(66.0, 100.0, "#c", "C"),
            ],
            ..Default::default()
        };
        let layout = compute_gauge_layout(500.0, 375.0, 50.0, &config).unwrap();
        let arcs = &layout.zone_arcs;
        assert_eq!(arcs.len(), 3);

        let gap = 2.0_f64.to_radians();
        assert!((arcs[1].start_angle - arcs[0].end_angle - gap).abs() < 1e-9);
        assert!((arcs[2].start_angle - arcs[1].end_angle - gap).abs() < 1e-9);
        assert!((arcs[0].start_angle - layout.start_angle).abs() < 1e-9);
        assert!((arcs[2].end_angle - layout.end_angle).abs() < 1e-9);
    }

    #[wasm_bindgen_test]
    fn zone_arcs_mark_first_and_last_by_original_index() {
        let config = GaugeChartConfig {
            min: 0.0,
            max: 100.0,
            zones: vec![
                GaugeZone::new(0.0, 33.0, "#a", "A"),
                GaugeZone::new(33.0, 66.0, "#b", "B"),
                GaugeZone::new(66.0, 100.0, "#c", "C"),
            ],
            ..Default::default()
        };
        let layout = compute_gauge_layout(500.0, 375.0, 50.0, &config).unwrap();
        let arcs = &layout.zone_arcs;
        assert!(arcs[0].is_first);
        assert!(!arcs[1].is_first);
        assert!(!arcs[1].is_last);
        assert!(arcs[2].is_last);
    }

    #[wasm_bindgen_test]
    fn zone_arcs_skip_zones_clamped_to_empty() {
        let config = GaugeChartConfig {
            min: 0.0,
            max: 100.0,
            zones: vec![
                GaugeZone::new(0.0, 50.0, "#a", "A"),
                GaugeZone::new(150.0, 200.0, "#b", "B"),
                GaugeZone::new(50.0, 100.0, "#c", "C"),
            ],
            ..Default::default()
        };
        let layout = compute_gauge_layout(500.0, 375.0, 50.0, &config).unwrap();
        assert_eq!(layout.zone_arcs.len(), 2);
        assert_eq!(layout.zone_arcs[0].color, "#a");
        assert_eq!(layout.zone_arcs[1].color, "#c");
        assert!(layout.use_zone_style);
    }

    #[wasm_bindgen_test]
    fn zone_arcs_skip_when_gap_collapses_zone() {
        let config = GaugeChartConfig {
            min: 0.0,
            max: 100.0,
            zone_gap_degrees: 10.0,
            zones: vec![
                GaugeZone::new(0.0, 10.0, "#a", "A"),
                GaugeZone::new(50.0, 51.0, "#b", "B"),
                GaugeZone::new(90.0, 100.0, "#c", "C"),
            ],
            ..Default::default()
        };
        let layout = compute_gauge_layout(500.0, 375.0, 50.0, &config).unwrap();
        assert_eq!(layout.zone_arcs.len(), 2);
        assert_eq!(layout.zone_arcs[0].color, "#a");
        assert_eq!(layout.zone_arcs[1].color, "#c");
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

    fn credit_score_config() -> GaugeChartConfig {
        GaugeChartConfig {
            min: 300.0,
            max: 850.0,
            zones: vec![
                GaugeZone::new(300.0, 579.0, "#e11d48", "VERY POOR"),
                GaugeZone::new(579.0, 669.0, "#d97706", "POOR"),
                GaugeZone::new(669.0, 739.0, "#eab308", "FAIR"),
                GaugeZone::new(739.0, 799.0, "#84cc16", "GOOD"),
                GaugeZone::new(799.0, 850.0, "#16a34a", "EXCELLENT"),
            ],
            ..Default::default()
        }
    }

    #[wasm_bindgen_test]
    fn test_draw_gauge_chart_credit_score_style() {
        let Some(context) = mock_context() else {
            return;
        };
        draw_gauge_chart(&context, 500.0, 380.0, 800.0, &credit_score_config());
    }

    #[wasm_bindgen_test]
    fn test_draw_gauge_chart_progress_style() {
        let Some(context) = mock_context() else {
            return;
        };
        let config = GaugeChartConfig {
            label: "Battery".to_string(),
            unit: "%".to_string(),
            ..Default::default()
        };
        draw_gauge_chart(&context, 500.0, 380.0, 72.0, &config);
    }

    #[wasm_bindgen_test]
    fn test_draw_gauge_chart_small_canvas() {
        let Some(context) = mock_context() else {
            return;
        };
        draw_gauge_chart(&context, 180.0, 140.0, 800.0, &credit_score_config());
    }
}
