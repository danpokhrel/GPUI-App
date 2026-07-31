use std::collections::HashMap;

use chrono::Datelike;
use gpui::{Context, Entity, SharedString, Subscription, Window, div, prelude::*, px, rgb};

use crate::app::{AppState, today};
use crate::components::amount::{Amount, AmountSize};
use crate::components::card::Card;
use crate::components::chart::{LineChart, LineSeries};
use crate::models::TransactionType;
use crate::theme;

pub struct ReportsView {
    app_state: Entity<AppState>,
    _subscription: Subscription,
}

impl ReportsView {
    pub fn new(app_state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&app_state, |_, _, cx| cx.notify());
        Self {
            app_state,
            _subscription: subscription,
        }
    }

    /// The last six months, oldest first, as (year, month) pairs.
    fn last_six_months() -> Vec<(i32, u32)> {
        let now = today();
        let mut first = match chrono::NaiveDate::from_ymd_opt(now.year(), now.month(), 1) {
            Some(d) => d,
            None => return vec![(now.year(), now.month())],
        };
        let mut months = vec![(first.year(), first.month())];
        for _ in 0..5 {
            let Some(last_of_prev) = first.pred_opt() else {
                break;
            };
            match chrono::NaiveDate::from_ymd_opt(last_of_prev.year(), last_of_prev.month(), 1) {
                Some(d) => {
                    first = d;
                    months.push((d.year(), d.month()));
                }
                None => break,
            }
        }
        months.reverse();
        months
    }
}

impl Render for ReportsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.app_state.read(cx);
        let months = Self::last_six_months();

        // --- Monthly summary table ------------------------------------------
        let summary: Vec<(i32, u32, i64, i64)> = months
            .iter()
            .map(|&(y, m)| {
                let (income, expenses) = state.month_totals(y, m);
                (y, m, income, expenses)
            })
            .collect();

        let money_cell = |amount: gpui::AnyElement| {
            div()
                .w(px(130.))
                .flex_shrink_0()
                .flex()
                .justify_end()
                .child(amount)
        };

        let summary_rows = summary.iter().map(|(y, m, income, expenses)| {
            div()
                .flex()
                .items_center()
                .py_2()
                .border_b_1()
                .border_color(rgb(theme::BORDER))
                .child(div().flex_1().text_sm().child(theme::month_label(*y, *m)))
                .child(money_cell(
                    Amount::new(*income)
                        .size(AmountSize::Sm)
                        .show_plus()
                        .into_any_element(),
                ))
                .child(money_cell(
                    Amount::new(-*expenses)
                        .size(AmountSize::Sm)
                        .into_any_element(),
                ))
                .child(money_cell(
                    Amount::new(*income - *expenses)
                        .size(AmountSize::Sm)
                        .show_plus()
                        .into_any_element(),
                ))
        });

        let summary_table = div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .pb_2()
                    .border_b_1()
                    .border_color(rgb(theme::BORDER))
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child("Month"),
                    )
                    .child(
                        div()
                            .w(px(130.))
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .text_right()
                            .child("Income"),
                    )
                    .child(
                        div()
                            .w(px(130.))
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .text_right()
                            .child("Expenses"),
                    )
                    .child(
                        div()
                            .w(px(130.))
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .text_right()
                            .child("Net"),
                    ),
            )
            .children(summary_rows);

        // --- Category spending trends -----------------------------------------
        let window_start = months
            .first()
            .and_then(|(y, m)| chrono::NaiveDate::from_ymd_opt(*y, *m, 1));

        let mut category_totals: HashMap<i64, i64> = HashMap::new();
        for txn in &state.transactions {
            if txn.txn_type != TransactionType::Expense {
                continue;
            }
            let (Some(cat_id), Some(start)) = (txn.category_id, window_start) else {
                continue;
            };
            if txn.date >= start {
                *category_totals.entry(cat_id).or_default() += txn.amount_cents;
            }
        }
        let mut top: Vec<(i64, i64)> = category_totals.into_iter().collect();
        top.sort_by_key(|&(_, amt)| std::cmp::Reverse(amt));
        top.truncate(4);

        let trend_series: Vec<LineSeries> = top
            .iter()
            .map(|(cat_id, _)| {
                let (label, color) = state
                    .category(*cat_id)
                    .map(|c| (c.name.clone(), c.color))
                    .unwrap_or_else(|| ("Unknown".to_string(), theme::TEXT_DIM));
                let values: Vec<f64> = months
                    .iter()
                    .map(|&(y, m)| state.spent_in_category(*cat_id, y, m) as f64 / 100.0)
                    .collect();
                LineSeries {
                    label: label.into(),
                    color,
                    values,
                }
            })
            .collect();

        // --- Net worth progression ---------------------------------------------
        // Net worth at the end of each month, computed by walking the current
        // balance backwards through each month's net change.
        let changes: Vec<i64> = summary
            .iter()
            .map(|(_, _, income, expenses)| income - expenses)
            .collect();
        let mut net_worth_points = vec![0_i64; changes.len()];
        let mut running = state.net_worth();
        for i in (0..changes.len()).rev() {
            net_worth_points[i] = running;
            running -= changes[i];
        }
        let net_worth_series = vec![LineSeries {
            label: "Net Worth".into(),
            color: theme::ACCENT,
            values: net_worth_points.iter().map(|v| *v as f64 / 100.0).collect(),
        }];

        let x_labels: Vec<SharedString> = months
            .iter()
            .map(|(_, m)| theme::month_abbr(*m).into())
            .collect();

        div()
            .id("reports-scroll")
            .debug_selector(|| "reports-page".to_string())
            .size_full()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_8()
                    .child(div().text_2xl().child("Reports"))
                    .child(
                        Card::new()
                            .child(div().text_base().child("Monthly Summary"))
                            .child(summary_table),
                    )
                    .child(
                        Card::new()
                            .child(
                                div()
                                    .text_base()
                                    .child("Spending Trends — Top Categories (per month, USD)"),
                            )
                            .child(if trend_series.is_empty() {
                                div()
                                    .py_8()
                                    .text_sm()
                                    .text_color(rgb(theme::TEXT_DIM))
                                    .child("No categorized expenses in the last six months.")
                                    .into_any_element()
                            } else {
                                LineChart::new(trend_series, x_labels.clone()).into_any_element()
                            }),
                    )
                    .child(
                        Card::new()
                            .child(div().text_base().child("Net Worth (USD)"))
                            .child(
                                LineChart::new(net_worth_series, x_labels)
                                    .filled()
                                    .into_any_element(),
                            ),
                    ),
            )
    }
}
