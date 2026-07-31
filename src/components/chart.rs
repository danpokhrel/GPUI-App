use gpui::{
    App, Bounds, PathBuilder, SharedString, Window, canvas, div, fill, point, prelude::*, px, rgb,
    rgba, size,
};

use crate::theme;

pub struct BarDatum {
    pub label: SharedString,
    pub value: i64,
    pub color: u32,
}

/// Vertical bar chart: bars painted on a `canvas()`, labels as a flex row
/// underneath (canvas text would require manual text shaping; div labels give
/// us truncation and layout for free).
#[derive(gpui::IntoElement)]
pub struct BarChart {
    bars: Vec<BarDatum>,
    height: f32,
}

impl BarChart {
    pub fn new(bars: Vec<BarDatum>) -> Self {
        Self {
            bars,
            height: 180.0,
        }
    }
}

impl RenderOnce for BarChart {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let max = self.bars.iter().map(|b| b.value).max().unwrap_or(0).max(1);

        let ratios: Vec<(f32, u32)> = self
            .bars
            .iter()
            .map(|b| (b.value as f32 / max as f32, b.color))
            .collect();

        let labels = self.bars.iter().map(|b| {
            div()
                .flex_1()
                .min_w_0()
                .text_center()
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .truncate()
                .child(b.label.clone())
        });

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let n = ratios.len();
                        if n == 0 {
                            return;
                        }
                        let slot = bounds.size.width / n as f32;
                        let bar_w = slot * 0.55;
                        for (i, (ratio, color)) in ratios.iter().enumerate() {
                            let h = (bounds.size.height - px(1.)) * *ratio;
                            let x = bounds.left() + slot * i as f32 + (slot - bar_w) / 2.0;
                            let y = bounds.bottom() - px(1.) - h;
                            window.paint_quad(fill(
                                Bounds::new(point(x, y), size(bar_w, h)),
                                rgb(*color),
                            ));
                        }
                        // Baseline.
                        window.paint_quad(fill(
                            Bounds::new(
                                point(bounds.left(), bounds.bottom() - px(1.)),
                                size(bounds.size.width, px(1.)),
                            ),
                            rgb(theme::BORDER),
                        ));
                    },
                )
                .h(px(self.height))
                .w_full(),
            )
            .child(div().flex().w_full().children(labels))
    }
}

pub struct LineSeries {
    pub label: SharedString,
    pub color: u32,
    pub values: Vec<f64>,
}

/// Multi-series line chart (or single-series area chart when `filled`).
/// Geometry is painted on a `canvas()`; legend and x-axis labels are divs.
#[derive(gpui::IntoElement)]
pub struct LineChart {
    series: Vec<LineSeries>,
    x_labels: Vec<SharedString>,
    height: f32,
    filled: bool,
}

impl LineChart {
    pub fn new(series: Vec<LineSeries>, x_labels: Vec<SharedString>) -> Self {
        Self {
            series,
            x_labels,
            height: 200.0,
            filled: false,
        }
    }

    /// Fill the area under the first series (net-worth style chart).
    pub fn filled(mut self) -> Self {
        self.filled = true;
        self
    }
}

impl RenderOnce for LineChart {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for series in &self.series {
            for &v in &series.values {
                min = min.min(v);
                max = max.max(v);
            }
        }
        if !min.is_finite() || !max.is_finite() {
            min = 0.0;
            max = 1.0;
        }
        if self.filled {
            min = min.min(0.0);
        }
        // Pad the range so lines don't touch the edges.
        let span = (max - min).max(1.0);
        min -= span * 0.05;
        max += span * 0.05;

        let plot: Vec<(u32, Vec<f64>)> = self
            .series
            .iter()
            .map(|s| (s.color, s.values.clone()))
            .collect();
        let filled = self.filled;

        let legend = self.series.iter().map(|s| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(div().size(px(10.)).rounded_full().bg(rgb(s.color)))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child(s.label.clone()),
                )
        });

        let x_labels = self.x_labels.iter().map(|l| {
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .whitespace_nowrap()
                .child(l.clone())
        });

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let n = plot.first().map(|(_, v)| v.len()).unwrap_or(0);
                        if n == 0 {
                            return;
                        }
                        let w = bounds.size.width;
                        let h = bounds.size.height;
                        let x_at = |i: usize| {
                            bounds.left()
                                + if n > 1 {
                                    w * (i as f32 / (n - 1) as f32)
                                } else {
                                    w / 2.0
                                }
                        };
                        let range = (max - min).max(f64::EPSILON);
                        let y_at = |v: f64| bounds.top() + h * (1.0 - ((v - min) / range) as f32);

                        // Gridlines at 25/50/75% + baseline.
                        for frac in [0.25_f32, 0.5, 0.75] {
                            let y = bounds.top() + h * frac;
                            window.paint_quad(fill(
                                Bounds::new(point(bounds.left(), y), size(w, px(1.))),
                                rgba((theme::BORDER << 8) | 0x55),
                            ));
                        }
                        window.paint_quad(fill(
                            Bounds::new(
                                point(bounds.left(), bounds.bottom() - px(1.)),
                                size(w, px(1.)),
                            ),
                            rgb(theme::BORDER),
                        ));

                        for (si, (color, values)) in plot.iter().enumerate() {
                            let points: Vec<_> = values
                                .iter()
                                .enumerate()
                                .map(|(i, v)| point(x_at(i), y_at(*v)))
                                .collect();
                            if points.is_empty() {
                                continue;
                            }

                            if filled && si == 0 {
                                let mut builder = PathBuilder::fill();
                                builder.move_to(point(points[0].x, bounds.bottom() - px(1.)));
                                for p in &points {
                                    builder.line_to(*p);
                                }
                                builder.line_to(point(
                                    points[points.len() - 1].x,
                                    bounds.bottom() - px(1.),
                                ));
                                builder.close();
                                if let Ok(path) = builder.build() {
                                    window.paint_path(path, rgba((*color << 8) | 0x30));
                                }
                            }

                            let mut builder = PathBuilder::stroke(px(2.));
                            for (i, p) in points.iter().enumerate() {
                                if i == 0 {
                                    builder.move_to(*p);
                                } else {
                                    builder.line_to(*p);
                                }
                            }
                            if let Ok(path) = builder.build() {
                                window.paint_path(path, rgb(*color));
                            }

                            // Vertex markers.
                            for p in &points {
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(p.x - px(2.5), p.y - px(2.5)),
                                        size(px(5.), px(5.)),
                                    ),
                                    rgb(*color),
                                ));
                            }
                        }
                    },
                )
                .h(px(self.height))
                .w_full(),
            )
            .child(div().flex().w_full().justify_between().children(x_labels))
            .child(div().flex().gap_4().flex_wrap().children(legend))
    }
}
