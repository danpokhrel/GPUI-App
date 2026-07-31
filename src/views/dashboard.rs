use chrono::Datelike;
use gpui::{Context, Entity, SharedString, Subscription, Window, div, prelude::*, px, rgb};

use crate::app::{AppState, today};
use crate::components::amount::{Amount, AmountColor, AmountSize};
use crate::components::card::Card;
use crate::components::chart::{BarChart, BarDatum};
use crate::components::table::category_badge;
use crate::theme;

pub struct DashboardView {
    app_state: Entity<AppState>,
    _subscription: Subscription,
}

impl DashboardView {
    pub fn new(app_state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&app_state, |_, _, cx| cx.notify());
        Self {
            app_state,
            _subscription: subscription,
        }
    }
}

impl Render for DashboardView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.app_state.read(cx);
        let now = today();
        let year = now.year();
        let month = now.month();

        let net_worth = state.net_worth();
        let (income, expenses) = state.month_totals(year, month);
        let spending = state.spending_by_category(year, month);

        // Top 6 categories; everything else folds into "Other".
        let mut bars: Vec<BarDatum> = Vec::new();
        let mut other = 0_i64;
        for (i, (cat_id, cents)) in spending.iter().enumerate() {
            if i < 6 {
                let (label, color) = state
                    .category(*cat_id)
                    .map(|c| (c.display_path(&state.categories), c.color))
                    .unwrap_or_else(|| ("Unknown".to_string(), theme::TEXT_DIM));
                bars.push(BarDatum {
                    label: SharedString::from(label),
                    value: *cents,
                    color,
                });
            } else {
                other += cents;
            }
        }
        if other > 0 {
            bars.push(BarDatum {
                label: "Other".into(),
                value: other,
                color: theme::PEACH,
            });
        }

        let recent: Vec<_> = state.transactions.iter().take(5).cloned().collect();

        let summary_card = |title: &'static str, amount: gpui::AnyElement, hint: String| {
            div().flex_1().min_w_0().child(
                Card::new()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(title),
                    )
                    .child(amount)
                    .child(div().text_xs().text_color(rgb(theme::TEXT_DIM)).child(hint)),
            )
        };

        let recent_rows = recent.into_iter().enumerate().map(|(i, txn)| {
            let (cat_name, cat_color) = txn
                .category_id
                .and_then(|id| state.category(id))
                .map(|c| (c.name.clone(), c.color))
                .unwrap_or_else(|| ("Uncategorized".to_string(), theme::TEXT_DIM));
            let signed = txn.amount_cents * txn.txn_type.sign();
            div()
                .id(("recent", i))
                .flex()
                .items_center()
                .gap_3()
                .py_2()
                .border_b_1()
                .border_color(rgb(theme::BORDER))
                .child(
                    div()
                        .w(px(72.))
                        .flex_shrink_0()
                        .text_sm()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child(txn.date.format("%b %d").to_string()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .child(txn.description.clone()),
                )
                .child(category_badge(cat_name.into(), cat_color))
                .child(Amount::new(signed).size(AmountSize::Sm).show_plus())
        });

        div()
            .id("dashboard-scroll")
            .debug_selector(|| "dashboard-page".to_string())
            .size_full()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_8()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_2xl().child("Dashboard"))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(theme::TEXT_DIM))
                                    .child(theme::month_label(year, month)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_4()
                            .child(summary_card(
                                "Net Worth",
                                Amount::new(net_worth)
                                    .size(AmountSize::Xl2)
                                    .color(AmountColor::Neutral)
                                    .into_any_element(),
                                format!("across {} accounts", state.accounts.len()),
                            ))
                            .child(summary_card(
                                "Income",
                                Amount::new(income)
                                    .size(AmountSize::Xl2)
                                    .show_plus()
                                    .into_any_element(),
                                "this month".to_string(),
                            ))
                            .child(summary_card(
                                "Expenses",
                                Amount::new(-expenses)
                                    .size(AmountSize::Xl2)
                                    .into_any_element(),
                                "this month".to_string(),
                            )),
                    )
                    .child(
                        Card::new()
                            .child(div().text_base().child(format!(
                                "Spending by Category — {}",
                                theme::month_label(year, month)
                            )))
                            .child(if bars.is_empty() {
                                div()
                                    .py_8()
                                    .text_sm()
                                    .text_color(rgb(theme::TEXT_DIM))
                                    .child("No expenses recorded this month.")
                                    .into_any_element()
                            } else {
                                BarChart::new(bars).into_any_element()
                            }),
                    )
                    .child(
                        Card::new()
                            .child(div().text_base().child("Recent Transactions"))
                            .child(div().flex().flex_col().children(recent_rows)),
                    ),
            )
    }
}
