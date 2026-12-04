use super::*;

pub(super) fn weather_root(
    snapshot: &Snapshot,
    alerts: &[WeatherAlert],
    error: Option<&str>,
    refreshing: bool,
    now: time::OffsetDateTime,
) -> ViewNode {
    let current = &snapshot.current;
    let today = snapshot.today();
    let current_row = ViewNode::row(
        vec![
            column(
                vec![
                    ViewNode::row(
                        vec![
                            ViewNode::icon("map-pin", 13.0).color(ColorSpec::Accent),
                            strong(&snapshot.location.name, 13.0),
                        ],
                        flow(4.0, Align::Center),
                    ),
                    ViewNode::row(
                        vec![
                            strong(temperature_label(current.temperature), 40.0),
                            text(snapshot.condition(), 14.0, ColorSpec::SecondaryText),
                        ],
                        flow(9.0, Align::Center),
                    ),
                ],
                3.0,
            )
            .sized(Size::Fill(1.0), Size::Auto),
            weather_icon(snapshot.icon(), 78.0),
        ],
        flow(10.0, Align::Center),
    )
    .sized(Size::Fill(1.0), Size::Auto);
    let mut temperatures = vec![temperature_stat("体感温度", current.apparent_temperature)];
    if let Some(day) = today {
        temperatures.push(temperature_stat("今日最高", day.high));
        temperatures.push(temperature_stat("今日最低", day.low));
    }
    let update_row = ViewNode::row(
        vec![
            text(
                format!("{} 更新", snapshot.updated_hm()),
                9.5,
                ColorSpec::SecondaryText,
            ),
            crate::builtins::refresh_button(refreshing),
        ],
        Flow {
            justify: Justify::SpaceBetween,
            ..flow(8.0, Align::Center)
        },
    )
    .sized(Size::Fill(1.0), Size::Auto);
    let hero = panel(
        column(
            vec![
                current_row,
                update_row,
                ViewNode::new(Node::Divider { vertical: false })
                    .sized(Size::Fill(1.0), Size::Fixed(1.0))
                    .color(ColorSpec::Border),
                ViewNode::row(temperatures, flow(8.0, Align::Center))
                    .sized(Size::Fill(1.0), Size::Auto),
            ],
            8.0,
        ),
        ColorSpec::AccentSubtle,
        [13.0, 8.0, 13.0, 11.0],
    );

    let mut sections = vec![hero];
    if error.is_some() {
        sections.push(text("暂未更新 · 显示上次预报", 11.0, ColorSpec::Warning));
    } else if let Some(alert) = alerts.first() {
        let extra = if alerts.len() > 1 {
            format!("等 {} 项", alerts.len())
        } else {
            String::new()
        };
        sections.push(panel(
            ViewNode::row(
                vec![
                    ViewNode::icon("triangle-alert", 14.0).color(ColorSpec::Warning),
                    text(
                        format!("{}{}", alert.short_title(), extra),
                        11.0,
                        ColorSpec::Warning,
                    ),
                ],
                flow(7.0, Align::Center),
            ),
            ColorSpec::SurfaceVariant,
            [9.0, 6.0, 9.0, 6.0],
        ));
    }
    sections.push(hourly_chart(snapshot, now));
    // Six cards, one three-column grid: the sun block fills the first row and
    // humidity/wind/rain the second, so the section stays exactly two rows.
    let mut metrics = Vec::with_capacity(6);
    if let Some(day) = today {
        metrics.push(metric(
            "sunrise",
            "日出",
            day.sunrise.clone(),
            ColorSpec::Warning,
        ));
        metrics.push(metric(
            "sunset",
            "日落",
            day.sunset.clone(),
            ColorSpec::Warning,
        ));
    }
    metrics.push(metric(
        "sun",
        "紫外线",
        format!("{:.0} · {}", current.uv_index, uv_level(current.uv_index)),
        ColorSpec::Accent,
    ));
    metrics.push(metric(
        "droplet",
        "湿度",
        format!("{}%", current.humidity),
        ColorSpec::Accent,
    ));
    metrics.push(metric(
        "wind",
        &format!(
            "{}风 · {}级",
            wind_direction(current.wind_direction),
            wind_level(current.wind_speed)
        ),
        format!("{:.0} km/h", current.wind_speed),
        ColorSpec::Accent,
    ));
    metrics.push(metric(
        "cloud-rain",
        "降水概率",
        format!("{}%", current.precipitation_probability),
        ColorSpec::Accent,
    ));
    sections.push(grid(metrics));

    let heading = ViewNode::row(
        vec![
            strong(format!("未来 {} 天", snapshot.daily.len()), 12.0),
            text("最高温  /  最低温", 10.0, ColorSpec::SecondaryText),
        ],
        Flow {
            justify: Justify::SpaceBetween,
            ..flow(5.0, Align::Center)
        },
    )
    .sized(Size::Fill(1.0), Size::Auto);
    let chart = ViewNode::new(Node::RangeChart {
        labels: snapshot.day_labels(),
        high: snapshot.daily.iter().map(|day| day.high as f32).collect(),
        low: snapshot.daily.iter().map(|day| day.low as f32).collect(),
        unit: "°".into(),
    })
    .sized(Size::Fill(1.0), Size::Fixed(92.0));
    sections.push(panel(
        column(vec![heading, chart], 3.0).sized(Size::Fill(1.0), Size::Auto),
        ColorSpec::SurfaceVariant,
        [11.0, 9.0, 11.0, 3.0],
    ));
    column(sections, 7.0).sized(Size::Fill(1.0), Size::Auto)
}

fn hourly_chart(snapshot: &Snapshot, now: time::OffsetDateTime) -> ViewNode {
    let points: Vec<_> = snapshot
        .upcoming_hours(now, HOURLY_COUNT)
        .into_iter()
        .map(|hour| {
            let label = time_hm(&hour.time);
            let asset = snapshot.hourly_icon(hour);
            let condition = hour
                .weather_code
                .filter(|_| asset != "meteo/not-available")
                .map_or("暂无天气信息", weather_description);
            LineChartPoint {
                tooltip: Some(format!("{label} · {condition}")),
                label,
                value: hour.temperature.map(|value| value as f32),
                image: Some(asset.into()),
            }
        })
        .collect();
    let chart = if points.is_empty() {
        text("暂无逐小时预报", 11.0, ColorSpec::SecondaryText)
    } else {
        ViewNode::new(Node::LineChart {
            points,
            unit: "°".into(),
        })
        .sized(Size::Fill(1.0), Size::Fixed(104.0))
        .color(ColorSpec::Accent)
    };
    panel(
        column(
            vec![strong(format!("未来 {HOURLY_COUNT} 小时"), 12.0), chart],
            3.0,
        ),
        ColorSpec::SurfaceVariant,
        [11.0, 9.0, 11.0, 5.0],
    )
}

pub(super) fn weather_icon(asset: &str, size: f32) -> ViewNode {
    ViewNode::new(Node::Image {
        asset: asset.into(),
    })
    .sized(Size::Fixed(size), Size::Fixed(size))
}

pub(super) fn temperature_label(value: f64) -> String {
    let rounded = value.round();
    if rounded < 0.0 {
        format!("−{:.0}°", rounded.abs())
    } else {
        format!("{:.0}°", rounded.abs())
    }
}

fn temperature_stat(label: &str, value: f64) -> ViewNode {
    column(
        vec![
            text(label, 10.0, ColorSpec::SecondaryText),
            strong(temperature_label(value), 15.0),
        ],
        2.0,
    )
    .sized(Size::Fill(1.0), Size::Auto)
}

fn flow(gap: f32, align: Align) -> Flow {
    Flow {
        gap: Some(gap),
        align,
        ..Default::default()
    }
}

fn column(children: Vec<ViewNode>, gap: f32) -> ViewNode {
    ViewNode::column(children, flow(gap, Align::Start))
}

fn text(value: impl Into<String>, size: f32, color: ColorSpec) -> ViewNode {
    ViewNode::text(
        value,
        TextStyle {
            font_size: FontSize::Relative(size / 12.0),
            align: Align::Start,
            ..Default::default()
        },
    )
    .color(color)
}

fn strong(value: impl Into<String>, size: f32) -> ViewNode {
    ViewNode::text(
        value,
        TextStyle {
            font_size: FontSize::Relative(size / 12.0),
            font_weight: FontWeight::Bold,
            align: Align::Start,
            ..Default::default()
        },
    )
}

fn panel(mut node: ViewNode, fill: ColorSpec, padding: [f32; 4]) -> ViewNode {
    node.style = Style {
        normal: Paint {
            background: Some(fill),
            corner_radius: Some(10.0),
            ..Default::default()
        },
        padding,
        ..Default::default()
    };
    node.sized(Size::Fill(1.0), Size::Auto)
}

fn metric(icon: &str, label: &str, value: String, accent: ColorSpec) -> ViewNode {
    panel(
        ViewNode::row(
            vec![
                ViewNode::icon(icon, 15.0).color(accent),
                column(
                    vec![
                        text(label, 9.5, ColorSpec::SecondaryText),
                        strong(value, 12.0),
                    ],
                    2.0,
                )
                .sized(Size::Fill(1.0), Size::Auto),
            ],
            flow(7.0, Align::Center),
        ),
        ColorSpec::SurfaceVariant,
        [9.0, 6.0, 9.0, 6.0],
    )
}

fn grid(children: Vec<ViewNode>) -> ViewNode {
    let mut grid = Grid::new(Columns::AutoFit {
        min_item_width: 102.0,
        max_columns: 3,
    });
    grid.column_gap = Some(6.0);
    grid.row_gap = Some(6.0);
    ViewNode::new(Node::Grid(grid, children)).sized(Size::Fill(1.0), Size::Auto)
}

pub(super) fn loading_root(auto_locate: bool, refreshing: bool) -> ViewNode {
    column(
        vec![
            strong("正在获取天气…", 15.0),
            text(
                if auto_locate {
                    "正在根据网络位置定位"
                } else {
                    "正在查询所选城市"
                },
                11.0,
                ColorSpec::SecondaryText,
            ),
            crate::builtins::refresh_button(refreshing),
        ],
        6.0,
    )
}

pub(super) fn error_root(error: &str, refreshing: bool) -> ViewNode {
    column(
        vec![
            strong("天气暂不可用", 15.0),
            ViewNode::text(
                error,
                TextStyle {
                    wrap: true,
                    align: Align::Start,
                    ..Default::default()
                },
            )
            .color(ColorSpec::SecondaryText)
            .sized(Size::Fill(1.0), Size::Auto),
            crate::builtins::refresh_button(refreshing),
        ],
        7.0,
    )
    .sized(Size::Fill(1.0), Size::Auto)
}
