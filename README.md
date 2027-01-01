# Visualize Yew
![Visualize Yew CI](https://github.com/elonaire/visualize-yew/actions/workflows/main.yml/badge.svg?branch=)
![Stable Version](https://img.shields.io/crates/v/visualize-yew)

This is a simple crate to help you visualize your data in the browser using Yew. It is a wrapper around the yew crate that provides a simple API to create charts.

**Note**: This crate is **NOW** available for use, all charts are customizable to your liking.

## Current Features
- [x] PieChart
- [x] LineChart
- [x] BarChart
- [x] DoughnutChart
- [x] Polar Area Chart
- [x] Radar Chart
- [x] Gauge Chart

## Live Examples
[Live Example](https://rust-yew.github.io/visualize-yew/)

**New/Upcoming Features:**
- [x] Area Chart
- [x] Customizable tooltip for all charts
- [ ] Toggleable legend for all charts
- [x] Polar Area Chart
- [x] Radar Chart
- [ ] Scatter Chart
- [x] Gauge Chart

This crate is built using the [Yew](https://yew.rs/docs/getting-started/introduction) framework and uses HTML5 canvas to render the charts.

## Usage
Add the following to your `Cargo.toml`:
```toml
[dependencies]
visualize-yew = { version = "0.2x.x", features = ["PieChart"] }
```

## Example
```rust
use yew::prelude::*;
use visualize_yew::pie_chart::{DataPoint as PieChartData, PieChart, PieChartConfig};

#[function_component]
fn Home() -> Html {
    let mut pie_chart_config = PieChartConfig::default();
    pie_chart_config.show_legend = true;

    let pie_data = vec![
        PieChartData::new("A", 10, ""),
        PieChartData::new("B", 20, ""),
        PieChartData::new("C", 30, ""),
        PieChartData::new("D", 40, ""),
    ];

    html! {
        // Chart will take the full width of the parent container
        <div>
            <PieChart data={pie_chart_data} config={pie_chart_config} />
        </div>
    }
}
```

## License
This project is licensed under both the MIT license and the Apache License (Version 2.0).

## Contribution
Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project by you, shall be dual licensed as above, without any additional terms or conditions.

## Acknowledgements
This project is inspired by the [Chart.js](https://www.chartjs.org/docs/latest/) library for JavaScript.
