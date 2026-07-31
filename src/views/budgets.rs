use std::rc::Rc;

use chrono::Datelike;
use gpui::{Context, Entity, Focusable, SharedString, Subscription, Window, div, prelude::*, rgb};

use crate::app::{AppState, parse_amount_to_cents, today};
use crate::components::button::{Button, ButtonVariant};
use crate::components::form::{TextInput, dropdown, field};
use crate::components::modal::Modal;
use crate::components::progress_bar::ProgressBar;
use crate::components::table::category_badge;
use crate::theme;

struct BudgetForm {
    editing_id: Option<i64>,
    category_id: Option<i64>,
    amount_input: Entity<TextInput>,
    error: Option<SharedString>,
    /// Two-click delete confirmation (see `request_delete`).
    delete_armed: bool,
}

pub struct BudgetsView {
    app_state: Entity<AppState>,
    form: Option<BudgetForm>,
    category_dropdown_open: bool,
    _subscription: Subscription,
}

impl BudgetsView {
    pub fn new(app_state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&app_state, |_, _, cx| cx.notify());
        Self {
            app_state,
            form: None,
            category_dropdown_open: false,
            _subscription: subscription,
        }
    }

    fn open_new_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = BudgetForm {
            editing_id: None,
            category_id: None,
            amount_input: cx.new(|cx| TextInput::new("0.00", cx).with_debug_name("budget-amount")),
            error: None,
            delete_armed: false,
        };
        self.form = Some(form);
        self.category_dropdown_open = false;
        cx.notify();
        if let Some(form) = &self.form {
            form.amount_input.focus_handle(cx).focus(window);
        }
    }

    fn open_edit(&mut self, budget_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let budget = self
            .app_state
            .read(cx)
            .budgets
            .iter()
            .find(|b| b.id == budget_id)
            .cloned();
        let Some(budget) = budget else { return };

        let form = BudgetForm {
            editing_id: Some(budget_id),
            category_id: Some(budget.category_id),
            amount_input: cx.new(|cx| TextInput::new("0.00", cx).with_debug_name("budget-amount")),
            error: None,
            delete_armed: false,
        };
        form.amount_input.update(cx, |input, cx| {
            input.set_content(format!("{:.2}", budget.amount_cents as f64 / 100.0), cx);
        });
        self.form = Some(form);
        self.category_dropdown_open = false;
        cx.notify();
        if let Some(form) = &self.form {
            form.amount_input.focus_handle(cx).focus(window);
        }
    }

    fn close_form(&mut self, cx: &mut Context<Self>) {
        self.form = None;
        cx.notify();
    }

    fn submit_form(&mut self, cx: &mut Context<Self>) {
        let Some(mut form) = self.form.take() else {
            return;
        };
        let amount_str = form.amount_input.read(cx).content().trim().to_string();

        let parsed: Result<(i64, i64), &str> = (|| {
            let amount = parse_amount_to_cents(&amount_str)
                .filter(|c| *c > 0)
                .ok_or("Budget amount must be a positive number.")?;
            let category_id = form.category_id.ok_or("Please choose a category.")?;
            Ok((category_id, amount))
        })();

        match parsed {
            Ok((category_id, amount_cents)) => {
                let result = self.app_state.update(cx, |state, cx| {
                    state.set_budget(category_id, amount_cents, cx)
                });
                if let Err(e) = result {
                    form.error = Some(format!("{e:#}").into());
                    self.form = Some(form);
                }
            }
            Err(message) => {
                form.error = Some(message.into());
                self.form = Some(form);
            }
        }
        cx.notify();
    }

    fn delete_form(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.form.take() else {
            return;
        };
        if let Some(id) = form.editing_id {
            self.app_state
                .update(cx, |state, cx| state.delete_budget(id, cx))
                .ok();
        }
        cx.notify();
    }

    /// Two-click delete: the first click arms the button (no destructive
    /// action); the second click within the same form session commits.
    fn request_delete(&mut self, cx: &mut Context<Self>) {
        let armed = self.form.as_ref().is_some_and(|f| f.delete_armed);
        if armed {
            self.delete_form(cx);
        } else if let Some(form) = self.form.as_mut() {
            form.delete_armed = true;
            cx.notify();
        }
    }

    /// Re-focus the form's primary field after a dropdown selection so the
    /// modal's `enter`/`escape` key context stays reachable.
    fn focus_form_primary(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = &self.form {
            form.amount_input.focus_handle(cx).focus(window);
        }
    }
}

impl Render for BudgetsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let now = today();
        let (year, month) = (now.year(), now.month());

        let budgets = self.app_state.read(cx).budgets.clone();
        let categories = self.app_state.read(cx).categories.clone();

        let rows =
            budgets.iter().map(|budget| {
                let spent =
                    self.app_state
                        .read(cx)
                        .spent_in_category(budget.category_id, year, month);
                let remaining = budget.amount_cents - spent;
                let ratio = if budget.amount_cents > 0 {
                    spent as f32 / budget.amount_cents as f32
                } else {
                    0.0
                };
                let (name, color) = categories
                    .iter()
                    .find(|c| c.id == budget.category_id)
                    .map(|c| (c.display_path(&categories), c.color))
                    .unwrap_or_else(|| ("Unknown".to_string(), theme::TEXT_DIM));
                let budget_id = budget.id;
                let this = this.clone();

                div()
                    .id(("budget-row", budget_id as usize))
                    .debug_selector(|| format!("budget-row:{budget_id}"))
                    .bg(rgb(theme::SURFACE))
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgb(theme::ACCENT)))
                    .on_click(move |_, window, cx| {
                        this.update(cx, |v, cx| v.open_edit(budget_id, window, cx));
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(category_badge(name.into(), color))
                            .child(div().flex_1())
                            .child(div().text_sm().text_color(rgb(theme::TEXT_DIM)).child(
                                format!(
                                    "{} of {}",
                                    theme::fmt_money(spent),
                                    theme::fmt_money(budget.amount_cents)
                                ),
                            )),
                    )
                    .child(ProgressBar::new(ratio))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::TEXT_DIM))
                                    .child(format!("{:.0}% used", ratio * 100.0)),
                            )
                            .child(if remaining >= 0 {
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::GREEN))
                                    .child(format!("{} left", theme::fmt_money(remaining)))
                                    .into_any_element()
                            } else {
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::RED))
                                    .child(format!("{} over", theme::fmt_money(-remaining)))
                                    .into_any_element()
                            }),
                    )
            });

        // Categories that don't have a budget yet (for the add form).
        let budgeted: std::collections::HashSet<i64> =
            budgets.iter().map(|b| b.category_id).collect();
        let available: Vec<_> = categories
            .iter()
            .filter(|c| !budgeted.contains(&c.id))
            .cloned()
            .collect();

        let modal = self.form.as_ref().map(|form| {
            let editing = form.editing_id.is_some();
            // When editing, the category is fixed; when adding, pick from available.
            let (options, ids): (Vec<SharedString>, Vec<i64>) = if editing {
                let category = categories.iter().find(|c| Some(c.id) == form.category_id);
                (
                    vec![
                        category
                            .map(|c| c.display_path(&categories).into())
                            .unwrap_or_else(|| "Unknown".into()),
                    ],
                    vec![form.category_id.unwrap_or(0)],
                )
            } else {
                (
                    available
                        .iter()
                        .map(|c| c.display_path(&categories).into())
                        .collect(),
                    available.iter().map(|c| c.id).collect(),
                )
            };
            let selected = form
                .category_id
                .and_then(|id| ids.iter().position(|c| *c == id));

            let mut modal = Modal::new(if editing { "Edit Budget" } else { "Add Budget" })
                .on_close({
                    let this = this.clone();
                    move |cx| {
                        this.update(cx, |v, cx| v.close_form(cx));
                    }
                })
                .on_submit({
                    let this = this.clone();
                    move |cx| {
                        this.update(cx, |v, cx| v.submit_form(cx));
                    }
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .w_full()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::TEXT_DIM))
                                .child("Category"),
                        )
                        .child(if editing {
                            div()
                                .px_3()
                                .py_2()
                                .rounded_md()
                                .bg(rgb(theme::MANTLE))
                                .border_1()
                                .border_color(rgb(theme::BORDER))
                                .text_sm()
                                .text_color(rgb(theme::TEXT_DIM))
                                .child(options.first().cloned().unwrap_or_else(|| "Unknown".into()))
                                .into_any_element()
                        } else {
                            dropdown(
                                "budget-category",
                                options,
                                selected,
                                self.category_dropdown_open,
                                {
                                    let this = this.clone();
                                    Rc::new(move |cx| {
                                        this.update(cx, |v, cx| {
                                            v.category_dropdown_open = !v.category_dropdown_open;
                                            cx.notify();
                                        });
                                    })
                                },
                                {
                                    let this = this.clone();
                                    let ids = ids.clone();
                                    Rc::new(move |i, window, cx| {
                                        let ids = ids.clone();
                                        this.update(cx, |v, cx| {
                                            if let Some(form) = &mut v.form {
                                                form.category_id = ids.get(i).copied();
                                            }
                                            v.category_dropdown_open = false;
                                            cx.notify();
                                            v.focus_form_primary(window, cx);
                                        });
                                    })
                                },
                            )
                            .into_any_element()
                        }),
                )
                .child(field("Monthly Budget (USD)", &form.amount_input));

            if let Some(error) = &form.error {
                modal = modal.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::RED))
                        .child(error.clone()),
                );
            }

            modal.child(
                div()
                    .flex()
                    .gap_2()
                    .justify_end()
                    .when(editing, |d| {
                        let delete_label = if form.delete_armed {
                            "Confirm Delete?"
                        } else {
                            "Delete"
                        };
                        d.child(
                            Button::new("delete-budget", delete_label)
                                .variant(ButtonVariant::Danger)
                                .on_click({
                                    let this = this.clone();
                                    move |_, _, cx| {
                                        this.update(cx, |v, cx| v.request_delete(cx));
                                    }
                                }),
                        )
                    })
                    .child(
                        Button::new("cancel-budget-form", "Cancel")
                            .variant(ButtonVariant::Ghost)
                            .on_click({
                                let this = this.clone();
                                move |_, _, cx| {
                                    this.update(cx, |v, cx| v.close_form(cx));
                                }
                            }),
                    )
                    .child(
                        Button::new("save-budget", "Save")
                            .variant(ButtonVariant::Primary)
                            .on_click({
                                let this = this.clone();
                                move |_, _, cx| {
                                    this.update(cx, |v, cx| v.submit_form(cx));
                                }
                            }),
                    ),
            )
        });

        div()
            .id("budgets-view")
            .debug_selector(|| "budgets-page".to_string())
            .relative()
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
                            .child(div().text_2xl().child("Budgets"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(theme::TEXT_DIM))
                                            .child(theme::month_label(year, month)),
                                    )
                                    .child(
                                        Button::new("add-budget", "+ Add Budget")
                                            .variant(ButtonVariant::Primary)
                                            .disabled(available.is_empty())
                                            .on_click({
                                                let this = this.clone();
                                                move |_, window, cx| {
                                                    this.update(cx, |v, cx| {
                                                        v.open_new_form(window, cx)
                                                    });
                                                }
                                            }),
                                    ),
                            ),
                    )
                    .when(budgets.is_empty(), |d| {
                        d.child(
                            div()
                                .py_8()
                                .text_sm()
                                .text_color(rgb(theme::TEXT_DIM))
                                .child("No budgets yet. Add one to start tracking spending."),
                        )
                    })
                    .child(div().flex().flex_col().gap_3().children(rows)),
            )
            .children(modal)
    }
}
