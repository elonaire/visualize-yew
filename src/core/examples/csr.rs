use web_sys::HtmlElement;
use yew::prelude::*;

use visualize_yew::{
    bar_chart::{BarChart, BarChartConfig, DataPoint as BarPoint},
    doughnut_chart::{DoughnutChart, DoughnutChartConfig},
    line_chart::{
        DataPoint as LinePoint, LineCurveChart, LineCurveChartConfig, Series as LineSeries,
    },
    pie_chart::{DataPoint as PiePoint, PieChart, PieChartConfig},
    utils::hooks::use_chart_data::use_chart_data,
};

// ── Data ────────────────────────────────────────────────────────

fn initial_volume() -> Vec<BarPoint> {
    vec![
        BarPoint::new("Mar 1", 82_400),
        BarPoint::new("Mar 2", 91_200),
        BarPoint::new("Mar 3", 78_900),
        BarPoint::new("Mar 4", 95_600),
        BarPoint::new("Mar 5", 88_100),
        BarPoint::new("Mar 8", 120_300),
        BarPoint::new("Mar 9", 145_700),
        BarPoint::new("Mar 10", 162_400),
        BarPoint::new("Mar 11", 138_900),
        BarPoint::new("Mar 12", 110_200),
        BarPoint::new("Mar 15", 98_700),
        BarPoint::new("Mar 16", 87_300),
        BarPoint::new("Mar 17", 76_500),
        BarPoint::new("Mar 18", 82_100),
        BarPoint::new("Mar 19", 91_400),
        BarPoint::new("Mar 22", 134_600),
        BarPoint::new("Mar 23", 158_200),
        BarPoint::new("Mar 24", 172_900),
        BarPoint::new("Mar 25", 143_500),
        BarPoint::new("Mar 26", 119_800),
        BarPoint::new("Mar 29", 102_300),
        BarPoint::new("Mar 30", 94_700),
        BarPoint::new("Mar 31", 88_500),
    ]
}

fn sector_exposure() -> Vec<(String, i32, String)> {
    vec![
        ("US Equities".into(), 45, "#4f46e5".into()),
        ("International".into(), 25, "#0891b2".into()),
        ("Fixed Income".into(), 15, "#16a34a".into()),
        ("Commodities".into(), 8, "#d97706".into()),
        ("Cash".into(), 7, "#9333ea".into()),
    ]
}

fn initial_metrics() -> Vec<(LineSeries, Vec<LinePoint>)> {
    vec![
        (
            LineSeries::new("Revenue", "#4f46e5"),
            vec![
                LinePoint::new(142_000),
                LinePoint::new(158_000),
                LinePoint::new(149_000),
                LinePoint::new(163_000),
                LinePoint::new(171_000),
                LinePoint::new(168_000),
                LinePoint::new(175_000),
            ],
        ),
        (
            LineSeries::new("Expenses", "#e11d48"),
            vec![
                LinePoint::new(98_000),
                LinePoint::new(104_000),
                LinePoint::new(99_000),
                LinePoint::new(112_000),
                LinePoint::new(108_000),
                LinePoint::new(115_000),
                LinePoint::new(110_000),
            ],
        ),
    ]
}

fn initial_x_labels() -> Vec<String> {
    vec![
        "Mon".into(),
        "Tue".into(),
        "Wed".into(),
        "Thu".into(),
        "Fri".into(),
        "Sat".into(),
        "Sun".into(),
    ]
}

fn portfolio_allocation() -> Vec<PiePoint> {
    vec![
        PiePoint::new("Tech", 42, "#4f46e5"),
        PiePoint::new("Healthcare", 18, "#0891b2"),
        PiePoint::new("Finance", 15, "#16a34a"),
        PiePoint::new("Energy", 12, "#d97706"),
        PiePoint::new("Consumer", 8, "#e11d48"),
        PiePoint::new("Other", 5, "#9333ea"),
    ]
}

// ── Component ───────────────────────────────────────────────────

#[function_component]
pub fn App() -> Html {
    let bar_ref = use_node_ref();
    let doughnut_ref = use_node_ref();
    let drawer_open = use_state(|| false);

    let volume = use_chart_data(initial_volume());
    let exposure = use_chart_data(sector_exposure());

    let line_ref = use_node_ref();
    let metrics = use_chart_data(initial_metrics());
    let x_labels = use_state(initial_x_labels);

    let pie_ref = use_node_ref();
    let allocation = use_chart_data(portfolio_allocation());

    // ── Drawer open/close ───────────────────────────────────────

    let on_open_drawer = {
        let drawer_open = drawer_open.clone();
        Callback::from(move |_| drawer_open.set(true))
    };

    let on_close_drawer = {
        let drawer_open = drawer_open.clone();
        Callback::from(move |_| drawer_open.set(false))
    };

    // ── Scroll helpers ──────────────────────────────────────────

    let on_scroll_to_bar = {
        let drawer_open = drawer_open.clone();
        let bar_ref = bar_ref.clone();
        Callback::from(move |_| {
            drawer_open.set(false);
            if let Some(el) = bar_ref.cast::<HtmlElement>() {
                el.scroll_into_view_with_bool(true);
            }
        })
    };

    let on_scroll_to_doughnut = {
        let drawer_open = drawer_open.clone();
        let doughnut_ref = doughnut_ref.clone();
        Callback::from(move |_| {
            drawer_open.set(false);
            if let Some(el) = doughnut_ref.cast::<HtmlElement>() {
                el.scroll_into_view_with_bool(true);
            }
        })
    };

    let on_scroll_to_line = {
        let drawer_open = drawer_open.clone();
        let line_ref = line_ref.clone();
        Callback::from(move |_| {
            drawer_open.set(false);
            if let Some(el) = line_ref.cast::<HtmlElement>() {
                el.scroll_into_view_with_bool(true);
            }
        })
    };

    let on_scroll_to_pie = {
        let drawer_open = drawer_open.clone();
        let pie_ref = pie_ref.clone();
        Callback::from(move |_| {
            drawer_open.set(false);
            if let Some(el) = pie_ref.cast::<HtmlElement>() {
                el.scroll_into_view_with_bool(true);
            }
        })
    };

    // ── Drawer classes ──────────────────────────────────────────

    let drawer_class = if *drawer_open {
        "drawer open"
    } else {
        "drawer"
    };
    let backdrop_class = if *drawer_open {
        "drawer-backdrop open"
    } else {
        "drawer-backdrop"
    };

    html! {
        <div class="dashboard">
            // Topbar
            <header class="topbar">
                <button class="topbar-button" onclick={on_open_drawer}>
                    <svg
                        width="20"
                        height="20"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2.5"
                        viewBox="0 0 24 24"
                    >
                        <path
                            stroke-linecap="round"
                            stroke-linejoin="round"
                            d="M4 6h16M4 12h16M4 18h16"
                        />
                    </svg>
                </button>
                <div>
                    <div class="topbar-title">{"visualize-yew"}</div>
                    <div class="topbar-subtitle">{"Live Demo"}</div>
                </div>
            </header>

            // Drawer Backdrop
            <div class={backdrop_class} onclick={on_close_drawer.clone()} />

            // Drawer
            <div class={drawer_class}>
                <div class="drawer-header">
                    <div class="drawer-title">{"CHARTS"}</div>
                    <button class="topbar-button" onclick={on_close_drawer}>
                        <svg
                            width="18"
                            height="18"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="3"
                            viewBox="0 0 24 24"
                        >
                            <path
                                stroke-linecap="round"
                                stroke-linejoin="round"
                                d="M6 18L18 6M6 6l12 12"
                            />
                        </svg>
                    </button>
                </div>
                <nav>
                    <button class="nav-button" onclick={on_scroll_to_bar}>
                        {"Bar Chart"}
                    </button>
                    <button class="nav-button" onclick={on_scroll_to_doughnut}>
                        {"Doughnut Chart"}
                    </button>
                    <button class="nav-button" onclick={on_scroll_to_line}>{"Line Chart"}</button>
                    <button class="nav-button" onclick={on_scroll_to_pie}>{"Pie Chart"}</button>
                </nav>
            </div>

            <div class="layout">
                <main class="main">
                    <div class="content">
                        <div class="header">
                            <h1>{"Visualize Yew"}</h1>
                            <p>
                                {"High-performance canvas charts for Yew with support for reactivity."}
                            </p>
                        </div>

                        // ── Bar Chart ───────────────────────────────
                        <div class="card" ref={bar_ref}>
                            <div class="section-header">
                                <h2 class="section-title">{"Bar Chart - Volume"}</h2>
                            </div>
                            <div class="chart-container">
                                <BarChart
                                    data={volume.get()}
                                    config={BarChartConfig::new(
                                        "#6366f1",
                                        "#e5e7eb",
                                        "#111827"
                                    )}
                                />
                            </div>
                        </div>

                        // ── Doughnut Chart ──────────────────────────
                        <div class="card" ref={doughnut_ref}>
                            <div class="section-header">
                                <h2 class="section-title">
                                    {"Doughnut Chart - Sector Exposure"}
                                </h2>
                            </div>
                            <div class="chart-container">
                                <DoughnutChart
                                    data={exposure.get()}
                                    config={DoughnutChartConfig { show_legend: true }}
                                />
                            </div>
                        </div>

                        <div class="card" ref={line_ref}>
                            <div class="section-header">
                                <h2 class="section-title">{"Line Chart - Revenue vs Expenses"}</h2>
                            </div>
                            <div class="chart-container">
                                <LineCurveChart
                                    data={metrics.get()}
                                    x={(*x_labels).clone()}
                                    config={LineCurveChartConfig {
                                        show_area_chart: true,
                                        x_axis_title: "Day".to_string(),
                                        y_axis_title: "USD".to_string(),
                                        ..Default::default()
                                    }}
                                />
                            </div>
                        </div>

                        <div class="card" ref={pie_ref}>
                            <div class="section-header">
                                <h2 class="section-title">{"Pie Chart - Portfolio Allocation"}</h2>
                            </div>
                            <div class="chart-container">
                                <PieChart
                                    data={allocation.get()}
                                    config={PieChartConfig { show_legend: true, ..Default::default() }}
                                />
                            </div>
                        </div>

                        <div class="footer-note">
                            {"Built with Yew • Canvas rendered • Fully responsive"}
                        </div>
                    </div>
                </main>
            </div>
        </div>
    }
}

fn main() {
    yew::Renderer::<App>::new().render();
}
