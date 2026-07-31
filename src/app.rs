use std::collections::HashMap;

use anyhow::Result;
use chrono::{Datelike, NaiveDate};
use gpui::{
    AnyView, App, AppContext, Context, Entity, FocusHandle, Subscription, Window, div, prelude::*,
    rgb,
};
use rusqlite::Connection;

use crate::db::{accounts, budgets, categories, transactions};
use crate::models::{Account, Budget, Category, NewTransaction, Transaction, TransactionType};
use crate::theme;
use crate::views::{
    accounts::AccountsView, budgets::BudgetsView, categories::CategoriesView,
    dashboard::DashboardView, reports::ReportsView, sidebar::Sidebar,
    transactions::TransactionsView,
};
use crate::{
    NavigateAccounts, NavigateBudgets, NavigateCategories, NavigateDashboard, NavigateReports,
    NavigateTransactions, NewTransaction as NewTransactionAction,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Dashboard,
    Transactions,
    Accounts,
    Budgets,
    Categories,
    Reports,
}

impl Route {
    pub fn all() -> [Route; 6] {
        [
            Route::Dashboard,
            Route::Transactions,
            Route::Accounts,
            Route::Budgets,
            Route::Categories,
            Route::Reports,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Route::Dashboard => "Dashboard",
            Route::Transactions => "Transactions",
            Route::Accounts => "Accounts",
            Route::Budgets => "Budgets",
            Route::Categories => "Categories",
            Route::Reports => "Reports",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Route::Dashboard => "📊",
            Route::Transactions => "💸",
            Route::Accounts => "🏦",
            Route::Budgets => "🎯",
            Route::Categories => "🏷️",
            Route::Reports => "📈",
        }
    }
}

/// Root application state entity. Owns the database connection, the current
/// route, and in-memory caches of all tables. Every mutation writes through to
/// SQLite, refreshes the caches, and calls `cx.notify()` so observing views
/// re-render.
pub struct AppState {
    pub db: Connection,
    pub route: Route,
    pub accounts: Vec<Account>,
    pub balances: HashMap<i64, i64>,
    pub txn_counts: HashMap<i64, i64>,
    pub categories: Vec<Category>,
    pub transactions: Vec<Transaction>,
    pub budgets: Vec<Budget>,
    pub last_error: Option<String>,
}

impl AppState {
    pub fn new(db: Connection) -> Self {
        let mut state = Self {
            db,
            route: Route::Dashboard,
            accounts: Vec::new(),
            balances: HashMap::new(),
            txn_counts: HashMap::new(),
            categories: Vec::new(),
            transactions: Vec::new(),
            budgets: Vec::new(),
            last_error: None,
        };
        state.reload();
        state
    }

    pub fn reload(&mut self) {
        if let Err(e) = self.try_reload() {
            self.last_error = Some(format!("Failed to load data: {e:#}"));
        }
    }

    fn try_reload(&mut self) -> Result<()> {
        self.accounts = accounts::list(&self.db)?;
        self.balances = accounts::balances(&self.db)?;
        self.txn_counts = accounts::transaction_counts(&self.db)?;
        self.categories = categories::list(&self.db)?;
        self.transactions = transactions::list(&self.db)?;
        self.budgets = budgets::list(&self.db)?;
        Ok(())
    }

    pub fn navigate(&mut self, route: Route, cx: &mut Context<Self>) {
        self.route = route;
        cx.notify();
    }

    // --- Derived data ------------------------------------------------------

    pub fn net_worth(&self) -> i64 {
        self.balances.values().sum()
    }

    pub fn account(&self, id: i64) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn category(&self, id: i64) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == id)
    }

    /// (income, expenses) in cents for the given month.
    pub fn month_totals(&self, year: i32, month: u32) -> (i64, i64) {
        let mut income = 0;
        let mut expenses = 0;
        for txn in &self.transactions {
            if txn.date.year() == year && txn.date.month() == month {
                match txn.txn_type {
                    TransactionType::Income => income += txn.amount_cents,
                    TransactionType::Expense => expenses += txn.amount_cents,
                }
            }
        }
        (income, expenses)
    }

    /// Expense totals per category for the given month, descending.
    pub fn spending_by_category(&self, year: i32, month: u32) -> Vec<(i64, i64)> {
        let mut totals: HashMap<i64, i64> = HashMap::new();
        for txn in &self.transactions {
            if txn.txn_type == TransactionType::Expense
                && txn.date.year() == year
                && txn.date.month() == month
                && let Some(cat_id) = txn.category_id
            {
                *totals.entry(cat_id).or_insert(0) += txn.amount_cents;
            }
        }
        let mut rows: Vec<(i64, i64)> = totals.into_iter().collect();
        rows.sort_by_key(|&(_, amt)| std::cmp::Reverse(amt));
        rows
    }

    /// Total expenses for a category in the given month.
    pub fn spent_in_category(&self, category_id: i64, year: i32, month: u32) -> i64 {
        self.transactions
            .iter()
            .filter(|t| {
                t.txn_type == TransactionType::Expense
                    && t.category_id == Some(category_id)
                    && t.date.year() == year
                    && t.date.month() == month
            })
            .map(|t| t.amount_cents)
            .sum()
    }

    // --- Mutations (write-through to SQLite, then refresh + notify) --------

    fn record<T>(&mut self, result: Result<T>, cx: &mut Context<Self>) -> Result<T> {
        match &result {
            Ok(_) => {
                self.reload();
            }
            Err(e) => {
                self.last_error = Some(format!("{e:#}"));
            }
        }
        cx.notify();
        result
    }

    pub fn add_transaction(&mut self, txn: &NewTransaction, cx: &mut Context<Self>) -> Result<()> {
        self.record(transactions::create(&self.db, txn), cx)
            .map(|_| ())
    }

    pub fn update_transaction(
        &mut self,
        id: i64,
        txn: &NewTransaction,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.record(transactions::update(&self.db, id, txn), cx)
    }

    pub fn delete_transaction(&mut self, id: i64, cx: &mut Context<Self>) -> Result<()> {
        self.record(transactions::delete(&self.db, id), cx)
    }

    /// Bulk insert (CSV import); returns the number of rows inserted.
    pub fn import_transactions(
        &mut self,
        txns: &[NewTransaction],
        cx: &mut Context<Self>,
    ) -> Result<usize> {
        self.record(transactions::create_many(&self.db, txns), cx)
    }

    pub fn add_account(
        &mut self,
        name: &str,
        account_type: crate::models::AccountType,
        starting_balance_cents: i64,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.record(
            accounts::create(&self.db, name, account_type, starting_balance_cents),
            cx,
        )
        .map(|_| ())
    }

    pub fn update_account(
        &mut self,
        id: i64,
        name: &str,
        account_type: crate::models::AccountType,
        starting_balance_cents: i64,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.record(
            accounts::update(&self.db, id, name, account_type, starting_balance_cents),
            cx,
        )
    }

    pub fn delete_account(&mut self, id: i64, cx: &mut Context<Self>) -> Result<()> {
        self.record(accounts::delete(&self.db, id), cx)
    }

    pub fn add_category(
        &mut self,
        name: &str,
        parent_id: Option<i64>,
        color: u32,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.record(categories::create(&self.db, name, parent_id, color), cx)
            .map(|_| ())
    }

    pub fn update_category(
        &mut self,
        id: i64,
        name: &str,
        parent_id: Option<i64>,
        color: u32,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.record(categories::update(&self.db, id, name, parent_id, color), cx)
    }

    pub fn delete_category(&mut self, id: i64, cx: &mut Context<Self>) -> Result<()> {
        self.record(categories::delete(&self.db, id), cx)
    }

    /// Create the budget for a category, or update the existing one.
    pub fn set_budget(
        &mut self,
        category_id: i64,
        amount_cents: i64,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let existing = self.budgets.iter().find(|b| b.category_id == category_id);
        let result = match existing {
            Some(b) => budgets::update(&self.db, b.id, amount_cents),
            None => budgets::create(&self.db, category_id, amount_cents).map(|_| ()),
        };
        self.record(result, cx)
    }

    pub fn delete_budget(&mut self, id: i64, cx: &mut Context<Self>) -> Result<()> {
        self.record(budgets::delete(&self.db, id), cx)
    }
}

/// Root view: fixed sidebar on the left, routed content on the right.
pub struct RootView {
    pub app_state: Entity<AppState>,
    focus_handle: gpui::FocusHandle,
    dashboard: Entity<DashboardView>,
    transactions: Entity<TransactionsView>,
    accounts: Entity<AccountsView>,
    budgets: Entity<BudgetsView>,
    categories: Entity<CategoriesView>,
    reports: Entity<ReportsView>,
    _subscription: Subscription,
}

impl RootView {
    pub fn new(app_state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&app_state, |_, _, cx| cx.notify());
        Self {
            dashboard: cx.new(|cx| DashboardView::new(app_state.clone(), cx)),
            transactions: cx.new(|cx| TransactionsView::new(app_state.clone(), cx)),
            accounts: cx.new(|cx| AccountsView::new(app_state.clone(), cx)),
            budgets: cx.new(|cx| BudgetsView::new(app_state.clone(), cx)),
            categories: cx.new(|cx| CategoriesView::new(app_state.clone(), cx)),
            reports: cx.new(|cx| ReportsView::new(app_state.clone(), cx)),
            focus_handle: cx.focus_handle(),
            app_state,
            _subscription: subscription,
        }
    }
}

impl RootView {
    fn go_dashboard(
        &mut self,
        _: &NavigateDashboard,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.app_state
            .update(cx, |s, cx| s.navigate(Route::Dashboard, cx));
    }

    fn go_transactions(
        &mut self,
        _: &NavigateTransactions,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.app_state
            .update(cx, |s, cx| s.navigate(Route::Transactions, cx));
    }

    fn go_accounts(&mut self, _: &NavigateAccounts, _window: &mut Window, cx: &mut Context<Self>) {
        self.app_state
            .update(cx, |s, cx| s.navigate(Route::Accounts, cx));
    }

    fn go_budgets(&mut self, _: &NavigateBudgets, _window: &mut Window, cx: &mut Context<Self>) {
        self.app_state
            .update(cx, |s, cx| s.navigate(Route::Budgets, cx));
    }

    fn go_categories(
        &mut self,
        _: &NavigateCategories,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.app_state
            .update(cx, |s, cx| s.navigate(Route::Categories, cx));
    }

    fn go_reports(&mut self, _: &NavigateReports, _window: &mut Window, cx: &mut Context<Self>) {
        self.app_state
            .update(cx, |s, cx| s.navigate(Route::Reports, cx));
    }

    fn new_transaction(
        &mut self,
        _: &NewTransactionAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.app_state
            .update(cx, |s, cx| s.navigate(Route::Transactions, cx));
        let transactions = self.transactions.clone();
        transactions.update(cx, |view, cx| view.open_new_form(window, cx));
    }
}

impl gpui::Focusable for RootView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for RootView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let route = self.app_state.read(cx).route;
        let last_error = self.app_state.read(cx).last_error.clone();

        let content: AnyView = match route {
            Route::Dashboard => self.dashboard.clone().into(),
            Route::Transactions => self.transactions.clone().into(),
            Route::Accounts => self.accounts.clone().into(),
            Route::Budgets => self.budgets.clone().into(),
            Route::Categories => self.categories.clone().into(),
            Route::Reports => self.reports.clone().into(),
        };

        div()
            .id("root")
            .key_context("Ledger")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::go_dashboard))
            .on_action(cx.listener(Self::go_transactions))
            .on_action(cx.listener(Self::go_accounts))
            .on_action(cx.listener(Self::go_budgets))
            .on_action(cx.listener(Self::go_categories))
            .on_action(cx.listener(Self::go_reports))
            .on_action(cx.listener(Self::new_transaction))
            .flex()
            .size_full()
            .bg(rgb(theme::BG))
            .text_color(rgb(theme::TEXT))
            .child(Sidebar::new(self.app_state.clone()))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(div().flex_1().min_h_0().child(content))
                    .when_some(last_error, |this, err| {
                        this.child(
                            div()
                                .px_4()
                                .py_2()
                                .bg(rgb(theme::RED))
                                .text_color(gpui::white())
                                .text_sm()
                                .child(err),
                        )
                    }),
            )
    }
}

/// Parse a user-entered amount string ("1234.56", "$1,234.56") into cents.
pub fn parse_amount_to_cents(input: &str) -> Option<i64> {
    let cleaned: String = input
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let value: f64 = cleaned.parse().ok()?;
    Some((value * 100.0).round() as i64)
}

/// Today's date, for defaults in forms.
pub fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}
