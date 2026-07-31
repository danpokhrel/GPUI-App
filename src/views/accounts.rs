use std::rc::Rc;

use gpui::{
    Context, Entity, Focusable, SharedString, Subscription, Window, div, prelude::*, px, rgb,
};

use crate::app::{AppState, parse_amount_to_cents};
use crate::components::amount::{Amount, AmountColor, AmountSize};
use crate::components::button::{Button, ButtonVariant};
use crate::components::form::{TextInput, dropdown, field};
use crate::components::modal::Modal;
use crate::models::AccountType;
use crate::theme;

struct AccountForm {
    editing_id: Option<i64>,
    name_input: Entity<TextInput>,
    account_type: AccountType,
    balance_input: Entity<TextInput>,
    error: Option<SharedString>,
    /// Two-click delete confirmation: the first click arms, the second
    /// commits. Resets whenever the form is (re)opened.
    delete_armed: bool,
}

pub struct AccountsView {
    app_state: Entity<AppState>,
    form: Option<AccountForm>,
    type_dropdown_open: bool,
    _subscription: Subscription,
}

impl AccountsView {
    pub fn new(app_state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&app_state, |_, _, cx| cx.notify());
        Self {
            app_state,
            form: None,
            type_dropdown_open: false,
            _subscription: subscription,
        }
    }

    fn open_new_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = AccountForm {
            editing_id: None,
            name_input: cx
                .new(|cx| TextInput::new("e.g. Main Checking", cx).with_debug_name("account-name")),
            account_type: AccountType::Checking,
            balance_input: cx
                .new(|cx| TextInput::new("0.00", cx).with_debug_name("account-balance")),
            error: None,
            delete_armed: false,
        };
        self.form = Some(form);
        self.type_dropdown_open = false;
        cx.notify();
        if let Some(form) = &self.form {
            form.name_input.focus_handle(cx).focus(window);
        }
    }

    fn open_edit(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let account = self.app_state.read(cx).account(id).cloned();
        let Some(account) = account else { return };

        let form = AccountForm {
            editing_id: Some(id),
            name_input: cx
                .new(|cx| TextInput::new("Account name", cx).with_debug_name("account-name")),
            account_type: account.account_type,
            balance_input: cx
                .new(|cx| TextInput::new("0.00", cx).with_debug_name("account-balance")),
            error: None,
            delete_armed: false,
        };
        form.name_input.update(cx, |input, cx| {
            input.set_content(account.name.clone(), cx);
        });
        form.balance_input.update(cx, |input, cx| {
            input.set_content(
                format!("{:.2}", account.starting_balance_cents as f64 / 100.0),
                cx,
            );
        });
        self.form = Some(form);
        self.type_dropdown_open = false;
        cx.notify();
        if let Some(form) = &self.form {
            form.name_input.focus_handle(cx).focus(window);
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
        let name = form.name_input.read(cx).content().trim().to_string();
        let balance_str = form.balance_input.read(cx).content().trim().to_string();

        let parsed = (|| {
            if name.is_empty() {
                return Err("Name is required.");
            }
            let starting =
                parse_amount_to_cents(&balance_str).ok_or("Starting balance must be a number.")?;
            Ok(starting)
        })();

        match parsed {
            Ok(starting_balance_cents) => {
                let result = self
                    .app_state
                    .update(cx, |state, cx| match form.editing_id {
                        Some(id) => state.update_account(
                            id,
                            &name,
                            form.account_type,
                            starting_balance_cents,
                            cx,
                        ),
                        None => {
                            state.add_account(&name, form.account_type, starting_balance_cents, cx)
                        }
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
                .update(cx, |state, cx| state.delete_account(id, cx))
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
            form.name_input.focus_handle(cx).focus(window);
        }
    }
}

impl Render for AccountsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let accounts = self.app_state.read(cx).accounts.clone();
        let balances = self.app_state.read(cx).balances.clone();
        let txn_counts = self.app_state.read(cx).txn_counts.clone();

        let cards = accounts.into_iter().map(|account| {
            let balance = balances.get(&account.id).copied().unwrap_or(0);
            let count = txn_counts.get(&account.id).copied().unwrap_or(0);
            let id = account.id;
            let this = this.clone();
            div()
                .id(("account-card", id as usize))
                .debug_selector(|| format!("account-card:{id}"))
                .w(px(280.))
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
                    this.update(cx, |v, cx| v.open_edit(id, window, cx));
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(account.account_type.icon())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_base()
                                .child(account.name.clone()),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child(account.account_type.label()),
                )
                .child(
                    Amount::new(balance)
                        .size(AmountSize::Xl)
                        .color(AmountColor::Neutral),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child(format!(
                            "{count} transaction{}",
                            if count == 1 { "" } else { "s" }
                        )),
                )
        });

        let modal =
            self.form.as_ref().map(|form| {
                let editing = form.editing_id.is_some();
                let type_options: Vec<SharedString> = AccountType::all()
                    .iter()
                    .map(|t| format!("{}  {}", t.icon(), t.label()).into())
                    .collect();
                let type_selected = AccountType::all()
                    .iter()
                    .position(|t| *t == form.account_type);
                let txn_count = form
                    .editing_id
                    .and_then(|id| txn_counts.get(&id).copied())
                    .unwrap_or(0);

                let mut modal = Modal::new(if editing {
                    "Edit Account"
                } else {
                    "Add Account"
                })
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
                .child(field("Name", &form.name_input))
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
                                .child("Account Type"),
                        )
                        .child(dropdown(
                            "account-type",
                            type_options,
                            type_selected,
                            self.type_dropdown_open,
                            {
                                let this = this.clone();
                                Rc::new(move |cx| {
                                    this.update(cx, |v, cx| {
                                        v.type_dropdown_open = !v.type_dropdown_open;
                                        cx.notify();
                                    });
                                })
                            },
                            {
                                let this = this.clone();
                                Rc::new(move |i, window, cx| {
                                    this.update(cx, |v, cx| {
                                        if let Some(form) = &mut v.form
                                            && let Some(kind) = AccountType::all().get(i)
                                        {
                                            form.account_type = *kind;
                                        }
                                        v.type_dropdown_open = false;
                                        cx.notify();
                                        v.focus_form_primary(window, cx);
                                    });
                                })
                            },
                        )),
                )
                .child(field("Starting Balance (USD)", &form.balance_input));

                if editing && txn_count > 0 {
                    modal = modal.child(div().text_xs().text_color(rgb(theme::YELLOW)).child(
                        format!(
                            "Deleting this account also deletes its {txn_count} transaction{}.",
                            if txn_count == 1 { "" } else { "s" }
                        ),
                    ));
                }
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
                                Button::new("delete-account", delete_label)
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
                            Button::new("cancel-account-form", "Cancel")
                                .variant(ButtonVariant::Ghost)
                                .on_click({
                                    let this = this.clone();
                                    move |_, _, cx| {
                                        this.update(cx, |v, cx| v.close_form(cx));
                                    }
                                }),
                        )
                        .child(
                            Button::new("save-account", "Save")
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
            .id("accounts-view")
            .debug_selector(|| "accounts-page".to_string())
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
                            .child(div().text_2xl().child("Accounts"))
                            .child(
                                Button::new("add-account", "+ Add Account")
                                    .variant(ButtonVariant::Primary)
                                    .on_click({
                                        let this = this.clone();
                                        move |_, window, cx| {
                                            this.update(cx, |v, cx| v.open_new_form(window, cx));
                                        }
                                    }),
                            ),
                    )
                    .child(div().flex().flex_wrap().gap_4().children(cards)),
            )
            .children(modal)
    }
}
