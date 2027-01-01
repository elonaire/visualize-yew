//! # Visualize Yew
//!
//! `Visualize Yew` is a simple crate to help you visualize your data in the browser using Yew. It is a wrapper around the yew crate that provides a simple API to render charts.
//!
//! ## Features
//!
//! - `BarChart` — Renders a standard bar chart.
//! - `PieChart` — Renders a pie chart.
//! - `LineCurveChart` — Renders a line chart with optional curve smoothing.
//! - `DoughnutChart` — Renders a doughnut chart similar to a pie chart but with a hole in the center.
//! - `GaugeChart` — Renders a gauge chart.
//! - `PolarAreaChart` — Renders a polar area chart.
//! - `RadarChart` — Renders a radar chart.
//! - `CandlestickChart` — Renders a candlestick chart.
//!
//! Enable the desired chart(s) in your `Cargo.toml`:
//!
//! ```toml
//! visualize-yew = { version = "0.2x.x", features = ["BarChart", "PieChart"] }
//! ```
//!
//! ## Example
//!
//! ```rust
//! # #[cfg(feature = "PieChart")]
//! # {
//! use yew::prelude::*;
//! use visualize_yew::pie_chart::{DataPoint as PieChartData, PieChart, PieChartConfig};
//!
//! #[function_component]
//! fn Home() -> Html {
//!     let pie_chart_config = PieChartConfig {
//!         show_legend: true,
//!         ..Default::default()
//!     };
//!
//!     let pie_data = vec![
//!         PieChartData::new("A", 10, "#4f46e5"),
//!         PieChartData::new("B", 20, "#0891b2"),
//!         PieChartData::new("C", 30, "#16a34a"),
//!         PieChartData::new("D", 40, "#d97706"),
//!     ];
//!
//!     html! {
//!         // Chart will take the full width of the parent container
//!         <div>
//!             <PieChart data={pie_data} config={pie_chart_config} />
//!         </div>
//!     }
//! }
//! # }
//! ```

pub mod charts;
pub mod utils;

#[cfg(feature = "BarChart")]
/// Renders a bar chart.
///
/// This feature is enabled by default.
pub use charts::bar_chart::bar_chart;

#[cfg(feature = "PieChart")]
/// Renders a pie chart.
///
/// Enable this via the `PieChart` feature in Cargo.toml.
pub use charts::pie_chart::pie_chart;

#[cfg(feature = "LineCurveChart")]
/// Renders a line chart with optional curves.
///
/// Enable this via the `LineCurveChart` feature in Cargo.toml.
pub use charts::line_chart::line_chart;

#[cfg(feature = "DoughnutChart")]
/// Renders a doughnut chart.
///
/// Enable this via the `DoughnutChart` feature in Cargo.toml.
pub use charts::doughnut_chart::doughnut_chart;

#[cfg(feature = "GaugeChart")]
/// Renders a gauge chart.
///
/// Enable this via the `GaugeChart` feature in Cargo.toml.
pub use charts::gauge_chart::gauge_chart;

#[cfg(feature = "PolarAreaChart")]
/// Renders a polar area chart.
///
/// Enable this via the `PolarAreaChart` feature in Cargo.toml.
pub use charts::polar_area_chart::polar_area_chart;

#[cfg(feature = "RadarChart")]
/// Renders a radar chart.
///
/// Enable this via the `RadarChart` feature in Cargo.toml.
pub use charts::radar_chart::radar_chart;

#[cfg(feature = "CandlestickChart")]
/// Renders a candlestick chart.
///
/// Enable this via the `CandlestickChart` feature in Cargo.toml.
pub use charts::candlestick_chart::candlestick_chart;
