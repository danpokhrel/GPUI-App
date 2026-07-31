use std::path::PathBuf;
use std::rc::Rc;

use chrono::NaiveDate;
use gpui::{
    Context, Entity, Focusable, ListAlignment, ListState, PathPromptOptions, SharedString,
    Subscription, Window, div, list, prelude::*, px, rgb,
};

use crate::app::{AppState, parse_amount_to_cents, today};
use crate::components::amount::{Amount, AmountSize};
use crate::components::button::{Button, ButtonVariant};
use crate::components::form::{TextInput, dropdown, field};
use crate::components::modal::Modal;
use crate::components::table::{category_badge, sort_indicator};
use crate::import::csv::{self, AnalyzedCsv, ParsedTxn, suggest_category};
use crate::models::{NewTransaction, TransactionType};
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortField {
    Date,
    Description,
    Account,
    Category,
    Amount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpenDropdown {
    FilterAccount,
    FilterCategory,
    FormAccount,
    FormCategory,
    ImportDate,
    ImportDesc,
    ImportAmount,
    ImportAccount,
}

/// State machine for the CSV import flow.
enum ImportState {
    Picking,
    Parsing(PathBuf),
    Mapping(Box<MappingState>),
    Importing,
    Done { inserted: usize, skipped: usize },
    Failed(SharedString),
}

struct MappingState {
    path: PathBuf,
    headers: Vec<SharedString>,
    preview: Vec<Vec<SharedString>>,
    total_rows: usize,
    skipped: usize,
    date_col: Option<usize>,
    desc_col: Option<usize>,
    amount_col: Option<usize>,
    account_id: Option<i64>,
    invert_sign: bool,
    error: Option<SharedString>,
}

struct TxnForm {
    editing_id: Option<i64>,
    date_input: Entity<TextInput>,
    desc_input: Entity<TextInput>,
    amount_input: Entity<TextInput>,
    account_id: Option<i64>,
    category_id: Option<i64>,
    txn_type: TransactionType,
    error: Option<SharedString>,
}

impl TxnForm {
    fn new(editing_id: Option<i64>, cx: &mut Context<TransactionsView>) -> Self {
        Self {
            editing_id,
            date_input: cx
                .new(|cx| TextInput::new("YYYY-MM-DD", cx).with_debug_name("txn-form-date")),
            desc_input: cx.new(|cx| {
                TextInput::new("e.g. Whole Foods Market", cx).with_debug_name("txn-form-desc")
            }),
            amount_input: cx
                .new(|cx| TextInput::new("0.00", cx).with_debug_name("txn-form-amount")),
            account_id: None,
            category_id: None,
            txn_type: TransactionType::Expense,
            error: None,
        }
    }
}

/// Display-ready row data, cloned into the list closure.
struct TxnRow {
    id: i64,
    date: SharedString,
    description: SharedString,
    account_name: SharedString,
    category: Option<(SharedString, u32)>,
    signed_cents: i64,
}

pub struct TransactionsView {
    app_state: Entity<AppState>,
    list_state: ListState,
    filtered_len: usize,
    search_input: Entity<TextInput>,
    start_input: Entity<TextInput>,
    end_input: Entity<TextInput>,
    account_filter: Option<i64>,
    category_filter: Option<i64>,
    sort: SortField,
    ascending: bool,
    open_dropdown: Option<OpenDropdown>,
    form: Option<TxnForm>,
    import: Option<ImportState>,
    _subscriptions: Vec<Subscription>,
}

impl TransactionsView {
    pub fn new(app_state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let search_input =
            cx.new(|cx| TextInput::new("Search descriptions…", cx).with_debug_name("txn-search"));
        let start_input =
            cx.new(|cx| TextInput::new("From: YYYY-MM-DD", cx).with_debug_name("txn-date-start"));
        let end_input =
            cx.new(|cx| TextInput::new("To: YYYY-MM-DD", cx).with_debug_name("txn-date-end"));

        let mut subscriptions = vec![cx.observe(&app_state, |_, _, cx| cx.notify())];
        for input in [&search_input, &start_input, &end_input] {
            subscriptions.push(cx.observe(input, |_, _, cx| cx.notify()));
        }

        Self {
            app_state,
            list_state: ListState::new(0, ListAlignment::Top, px(200.)),
            filtered_len: 0,
            search_input,
            start_input,
            end_input,
            account_filter: None,
            category_filter: None,
            sort: SortField::Date,
            ascending: false,
            open_dropdown: None,
            form: None,
            import: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn open_new_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.import = None;
        let form = TxnForm::new(None, cx);
        form.date_input.update(cx, |input, cx| {
            input.set_content(today().format("%Y-%m-%d").to_string(), cx);
        });
        self.form = Some(form);
        self.open_dropdown = None;
        cx.notify();
        if let Some(form) = &self.form {
            form.desc_input.focus_handle(cx).focus(window);
        }
    }

    fn open_edit(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.import = None;
        let txn = self
            .app_state
            .read(cx)
            .transactions
            .iter()
            .find(|t| t.id == id)
            .cloned();
        let Some(txn) = txn else { return };

        let mut form = TxnForm::new(Some(id), cx);
        form.date_input.update(cx, |input, cx| {
            input.set_content(txn.date.format("%Y-%m-%d").to_string(), cx);
        });
        form.desc_input.update(cx, |input, cx| {
            input.set_content(txn.description.clone(), cx);
        });
        form.amount_input.update(cx, |input, cx| {
            input.set_content(format!("{:.2}", txn.amount_cents as f64 / 100.0), cx);
        });
        form.account_id = Some(txn.account_id);
        form.category_id = txn.category_id;
        form.txn_type = txn.txn_type;

        self.form = Some(form);
        self.open_dropdown = None;
        cx.notify();
        if let Some(form) = &self.form {
            form.desc_input.focus_handle(cx).focus(window);
        }
    }

    fn close_form(&mut self, cx: &mut Context<Self>) {
        self.form = None;
        cx.notify();
    }

    /// Re-focus the form's primary field after a dropdown selection so the
    /// modal's `enter`/`escape` key context (active via the panel's
    /// rendered-ancestor key context) stays reachable — selecting a dropdown
    /// option otherwise leaves focus on the now-closed menu.
    fn focus_form_primary(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = &self.form {
            form.desc_input.focus_handle(cx).focus(window);
        }
    }

    fn toggle_dropdown(&mut self, which: OpenDropdown, cx: &mut Context<Self>) {
        self.open_dropdown = if self.open_dropdown == Some(which) {
            None
        } else {
            Some(which)
        };
        cx.notify();
    }

    fn toggle_sort(&mut self, field: SortField, cx: &mut Context<Self>) {
        if self.sort == field {
            self.ascending = !self.ascending;
        } else {
            self.sort = field;
            self.ascending = !matches!(field, SortField::Date);
        }
        cx.notify();
    }

    fn clear_filters(&mut self, cx: &mut Context<Self>) {
        self.account_filter = None;
        self.category_filter = None;
        for input in [&self.search_input, &self.start_input, &self.end_input] {
            input.update(cx, |input, cx| input.set_content("", cx));
        }
        cx.notify();
    }

    fn submit_form(&mut self, cx: &mut Context<Self>) {
        let Some(mut form) = self.form.take() else {
            return;
        };

        let date_str = form.date_input.read(cx).content().trim().to_string();
        let description = form.desc_input.read(cx).content().trim().to_string();
        let amount_str = form.amount_input.read(cx).content().trim().to_string();

        let parsed = (|| {
            if description.is_empty() {
                return Err("Description is required.");
            }
            let date = NaiveDate::parse_from_str(&date_str, "%Y-%m-%d")
                .map_err(|_| "Date must be YYYY-MM-DD.")?;
            let amount = parse_amount_to_cents(&amount_str)
                .filter(|c| *c > 0)
                .ok_or("Amount must be a positive number.")?;
            let account_id = form.account_id.ok_or("Please choose an account.")?;
            Ok((date, amount, account_id))
        })();

        match parsed {
            Ok((date, amount_cents, account_id)) => {
                let category_id = form.category_id.or_else(|| {
                    suggest_category(&description, &self.app_state.read(cx).categories)
                });
                let new_txn = NewTransaction {
                    account_id,
                    category_id,
                    date,
                    description,
                    amount_cents,
                    txn_type: form.txn_type,
                };
                let result = self
                    .app_state
                    .update(cx, |state, cx| match form.editing_id {
                        Some(id) => state.update_transaction(id, &new_txn, cx),
                        None => state.add_transaction(&new_txn, cx),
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
                .update(cx, |state, cx| state.delete_transaction(id, cx))
                .ok();
        }
        cx.notify();
    }

    fn parse_date_filter(content: &str) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(content.trim(), "%Y-%m-%d").ok()
    }

    // --- CSV import --------------------------------------------------------

    fn start_import(&mut self, cx: &mut Context<Self>) {
        self.form = None;
        self.import = Some(ImportState::Picking);
        cx.notify();

        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select a CSV file to import".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = receiver.await;
            this.update(cx, |v, cx| {
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            v.begin_analysis(path, cx);
                        } else {
                            v.import = None;
                            cx.notify();
                        }
                    }
                    Ok(Ok(None)) | Err(_) => {
                        // User cancelled the file dialog (or the channel closed).
                        v.import = None;
                        cx.notify();
                    }
                    Ok(Err(e)) => {
                        v.import = Some(ImportState::Failed(format!("{e:#}").into()));
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn begin_analysis(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.import = Some(ImportState::Parsing(path.clone()));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = csv::analyze(&path);
            this.update(cx, |v, cx| v.on_analyzed(path, result, cx))
                .ok();
        })
        .detach();
    }

    fn on_analyzed(
        &mut self,
        path: PathBuf,
        result: anyhow::Result<AnalyzedCsv>,
        cx: &mut Context<Self>,
    ) {
        self.import = Some(match result {
            Ok(analyzed) if analyzed.total_rows > 0 => {
                ImportState::Mapping(Box::new(MappingState {
                    path,
                    headers: analyzed.headers.iter().map(|h| h.clone().into()).collect(),
                    preview: analyzed
                        .preview
                        .iter()
                        .map(|row| row.iter().map(|f| f.clone().into()).collect())
                        .collect(),
                    total_rows: analyzed.total_rows,
                    skipped: analyzed.skipped,
                    date_col: analyzed.date_col,
                    desc_col: analyzed.desc_col,
                    amount_col: analyzed.amount_col,
                    account_id: None,
                    invert_sign: false,
                    error: None,
                }))
            }
            Ok(_) => ImportState::Failed("The selected file contains no data rows.".into()),
            Err(e) => ImportState::Failed(format!("{e:#}").into()),
        });
        cx.notify();
    }

    fn do_import(&mut self, cx: &mut Context<Self>) {
        let Some(ImportState::Mapping(mapping)) = self.import.take() else {
            return;
        };
        let (Some(date_col), Some(desc_col), Some(amount_col), Some(account_id)) = (
            mapping.date_col,
            mapping.desc_col,
            mapping.amount_col,
            mapping.account_id,
        ) else {
            let mut mapping = *mapping;
            mapping.error = Some("Map all columns and choose an account first.".into());
            self.import = Some(ImportState::Mapping(Box::new(mapping)));
            cx.notify();
            return;
        };

        self.import = Some(ImportState::Importing);
        cx.notify();
        let path = mapping.path.clone();
        let invert = mapping.invert_sign;
        cx.spawn(async move |this, cx| {
            let result = csv::load(&path, date_col, desc_col, amount_col, invert);
            this.update(cx, |v, cx| v.on_loaded(account_id, result, cx))
                .ok();
        })
        .detach();
    }

    fn on_loaded(
        &mut self,
        account_id: i64,
        result: anyhow::Result<(Vec<ParsedTxn>, usize)>,
        cx: &mut Context<Self>,
    ) {
        self.import = Some(match result {
            Ok((rows, skipped)) => {
                let new_txns: Vec<NewTransaction> = rows
                    .into_iter()
                    .map(|row| {
                        let category_id =
                            suggest_category(&row.description, &self.app_state.read(cx).categories);
                        NewTransaction {
                            account_id,
                            category_id,
                            date: row.date,
                            description: row.description,
                            amount_cents: row.amount_cents,
                            txn_type: row.txn_type,
                        }
                    })
                    .collect();
                match self
                    .app_state
                    .update(cx, |state, cx| state.import_transactions(&new_txns, cx))
                {
                    Ok(inserted) => ImportState::Done { inserted, skipped },
                    Err(e) => ImportState::Failed(format!("{e:#}").into()),
                }
            }
            Err(e) => ImportState::Failed(format!("{e:#}").into()),
        });
        cx.notify();
    }

    fn close_import(&mut self, cx: &mut Context<Self>) {
        self.import = None;
        cx.notify();
    }

    /// Filter + sort the cache into display rows.
    fn compute_rows(&self, cx: &mut Context<Self>) -> Vec<TxnRow> {
        let state = self.app_state.read(cx);
        let query = self.search_input.read(cx).content().trim().to_lowercase();
        let start = Self::parse_date_filter(self.start_input.read(cx).content());
        let end = Self::parse_date_filter(self.end_input.read(cx).content());

        let mut txns: Vec<_> = state
            .transactions
            .iter()
            .filter(|t| self.account_filter.is_none_or(|a| t.account_id == a))
            .filter(|t| {
                self.category_filter
                    .is_none_or(|c| t.category_id == Some(c))
            })
            .filter(|t| start.is_none_or(|s| t.date >= s))
            .filter(|t| end.is_none_or(|e| t.date <= e))
            .filter(|t| query.is_empty() || t.description.to_lowercase().contains(&query))
            .collect();

        let cat_name = |t: &&crate::models::Transaction| {
            t.category_id
                .and_then(|id| state.category(id))
                .map(|c| c.name.as_str())
                .unwrap_or("")
        };
        txns.sort_by(|a, b| {
            let ord = match self.sort {
                SortField::Date => a.date.cmp(&b.date),
                SortField::Description => a.description.cmp(&b.description),
                SortField::Account => a.account_id.cmp(&b.account_id),
                SortField::Category => cat_name(a).cmp(cat_name(b)),
                SortField::Amount => a.amount_cents.cmp(&b.amount_cents),
            };
            if self.ascending { ord } else { ord.reverse() }
        });

        txns.into_iter()
            .map(|t| {
                let account_name = state
                    .account(t.account_id)
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| "Unknown".to_string());
                let category = t.category_id.and_then(|id| {
                    state
                        .category(id)
                        .map(|c| (SharedString::from(c.name.clone()), c.color))
                });
                TxnRow {
                    id: t.id,
                    date: t.date.format("%b %d, %Y").to_string().into(),
                    description: t.description.clone().into(),
                    account_name: account_name.into(),
                    category,
                    signed_cents: t.amount_cents * t.txn_type.sign(),
                }
            })
            .collect()
    }

    fn column_header(
        label: &'static str,
        field: SortField,
        sort: SortField,
        ascending: bool,
        right_aligned: bool,
        view: &Entity<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let view = view.clone();
        let selector = match field {
            SortField::Date => "sort:date",
            SortField::Description => "sort:description",
            SortField::Account => "sort:account",
            SortField::Category => "sort:category",
            SortField::Amount => "sort:amount",
        };
        let mut cell = div()
            .id(label)
            .debug_selector(move || selector.to_string())
            .flex()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .text_xs()
            .text_color(if sort == field {
                rgb(theme::ACCENT)
            } else {
                rgb(theme::TEXT_DIM)
            })
            .hover(|s| s.text_color(rgb(theme::TEXT)))
            .on_click(move |_, _, cx| {
                view.update(cx, |v, cx| v.toggle_sort(field, cx));
            })
            .child(label)
            .child(sort_indicator(sort == field, ascending));
        if right_aligned {
            cell = cell.justify_end();
        }
        cell
    }

    fn render_row(row: &TxnRow, view: &Entity<Self>) -> gpui::Stateful<gpui::Div> {
        let id = row.id;
        let view = view.clone();
        div()
            .id(("txn-row", id as usize))
            .debug_selector(|| format!("txn-row:{id}"))
            .h(px(44.))
            .w_full()
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(theme::SURFACE)))
            .on_click(move |_, window, cx| {
                view.update(cx, |v, cx| v.open_edit(id, window, cx));
            })
            .child(
                div()
                    .w(px(96.))
                    .flex_shrink_0()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(row.date.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .child(row.description.clone()),
            )
            .child(
                div()
                    .w(px(120.))
                    .flex_shrink_0()
                    .truncate()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(row.account_name.clone()),
            )
            .child(
                div()
                    .w(px(140.))
                    .flex_shrink_0()
                    .child(match &row.category {
                        Some((name, color)) => {
                            category_badge(name.clone(), *color).into_any_element()
                        }
                        None => div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child("—")
                            .into_any_element(),
                    }),
            )
            .child(
                div()
                    .w(px(110.))
                    .flex_shrink_0()
                    .flex()
                    .justify_end()
                    .child(
                        Amount::new(row.signed_cents)
                            .size(AmountSize::Sm)
                            .show_plus(),
                    ),
            )
    }
}

impl Render for TransactionsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();

        let rows = self.compute_rows(cx);
        if self.filtered_len != rows.len() {
            self.list_state.reset(rows.len());
            self.filtered_len = rows.len();
        }
        let rows = Rc::new(rows);
        let total = self.app_state.read(cx).transactions.len();

        // Dropdown option lists.
        let accounts = self.app_state.read(cx).accounts.clone();
        let account_ids: Vec<i64> = accounts.iter().map(|a| a.id).collect();
        let account_names: Vec<SharedString> =
            accounts.iter().map(|a| a.name.clone().into()).collect();
        let categories = self.app_state.read(cx).categories.clone();
        let category_ids: Vec<i64> = categories.iter().map(|c| c.id).collect();
        let category_names: Vec<SharedString> = categories
            .iter()
            .map(|c| c.display_path(&categories).into())
            .collect();

        // --- Filter bar -----------------------------------------------------
        let mut filter_account_options = vec![SharedString::from("All Accounts")];
        filter_account_options.extend(account_names.iter().cloned());
        let filter_account_selected = self
            .account_filter
            .and_then(|id| account_ids.iter().position(|a| *a == id))
            .map(|p| p + 1);

        let mut filter_category_options = vec![SharedString::from("All Categories")];
        filter_category_options.extend(category_names.iter().cloned());
        let filter_category_selected = self
            .category_filter
            .and_then(|id| category_ids.iter().position(|c| *c == id))
            .map(|p| p + 1);

        let ids_for_filter = account_ids.clone();
        let cat_ids_for_filter = category_ids.clone();

        let filter_bar = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(div().text_xl().child("Transactions"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(format!("{} of {} shown", rows.len(), total)),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("import-csv", "Import CSV")
                            .variant(ButtonVariant::Secondary)
                            .on_click({
                                let this = this.clone();
                                move |_, _, cx| {
                                    this.update(cx, |v, cx| v.start_import(cx));
                                }
                            }),
                    )
                    .child(
                        Button::new("add-transaction", "+ Add Transaction")
                            .variant(ButtonVariant::Primary)
                            .on_click({
                                let this = this.clone();
                                move |_, window, cx| {
                                    this.update(cx, |v, cx| v.open_new_form(window, cx));
                                }
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_start()
                    .child(div().flex_1().min_w_0().child(self.search_input.clone()))
                    .child(div().w(px(160.)).flex_shrink_0().child(dropdown(
                        "filter-account",
                        filter_account_options,
                        filter_account_selected,
                        self.open_dropdown == Some(OpenDropdown::FilterAccount),
                        {
                            let this = this.clone();
                            Rc::new(move |cx| {
                                this.update(cx, |v, cx| {
                                    v.toggle_dropdown(OpenDropdown::FilterAccount, cx)
                                });
                            })
                        },
                        {
                            let this = this.clone();
                            Rc::new(move |i, _window, cx| {
                                let ids = ids_for_filter.clone();
                                this.update(cx, |v, cx| {
                                    v.account_filter = if i == 0 {
                                        None
                                    } else {
                                        ids.get(i - 1).copied()
                                    };
                                    v.open_dropdown = None;
                                    cx.notify();
                                });
                            })
                        },
                    )))
                    .child(div().w(px(180.)).flex_shrink_0().child(dropdown(
                        "filter-category",
                        filter_category_options,
                        filter_category_selected,
                        self.open_dropdown == Some(OpenDropdown::FilterCategory),
                        {
                            let this = this.clone();
                            Rc::new(move |cx| {
                                this.update(cx, |v, cx| {
                                    v.toggle_dropdown(OpenDropdown::FilterCategory, cx)
                                });
                            })
                        },
                        {
                            let this = this.clone();
                            Rc::new(move |i, _window, cx| {
                                let ids = cat_ids_for_filter.clone();
                                this.update(cx, |v, cx| {
                                    v.category_filter = if i == 0 {
                                        None
                                    } else {
                                        ids.get(i - 1).copied()
                                    };
                                    v.open_dropdown = None;
                                    cx.notify();
                                });
                            })
                        },
                    ))),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child("Date range:"),
                    )
                    .child(div().w(px(160.)).child(self.start_input.clone()))
                    .child(div().w(px(160.)).child(self.end_input.clone()))
                    .child(
                        Button::new("clear-filters", "Clear Filters")
                            .variant(ButtonVariant::Ghost)
                            .on_click({
                                let this = this.clone();
                                move |_, _, cx| {
                                    this.update(cx, |v, cx| v.clear_filters(cx));
                                }
                            }),
                    ),
            );

        // --- Column headers --------------------------------------------------
        let header = div()
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .child(div().w(px(96.)).flex_shrink_0().child(Self::column_header(
                "Date",
                SortField::Date,
                self.sort,
                self.ascending,
                false,
                &this,
            )))
            .child(div().flex_1().min_w_0().child(Self::column_header(
                "Description",
                SortField::Description,
                self.sort,
                self.ascending,
                false,
                &this,
            )))
            .child(div().w(px(120.)).flex_shrink_0().child(Self::column_header(
                "Account",
                SortField::Account,
                self.sort,
                self.ascending,
                false,
                &this,
            )))
            .child(div().w(px(140.)).flex_shrink_0().child(Self::column_header(
                "Category",
                SortField::Category,
                self.sort,
                self.ascending,
                false,
                &this,
            )))
            .child(div().w(px(110.)).flex_shrink_0().child(Self::column_header(
                "Amount",
                SortField::Amount,
                self.sort,
                self.ascending,
                true,
                &this,
            )));

        // --- Virtualized list ------------------------------------------------
        let rows_for_list = rows.clone();
        let this_for_list = this.clone();
        let list_el = list(self.list_state.clone(), move |ix, _window, _cx| {
            Self::render_row(&rows_for_list[ix], &this_for_list).into_any()
        })
        .flex_1()
        .min_h_0();

        // --- Modal form --------------------------------------------------------
        let modal = self.form.as_ref().map(|form| {
            let editing = form.editing_id.is_some();
            let form_account_selected = form
                .account_id
                .and_then(|id| account_ids.iter().position(|a| *a == id));
            let form_category_selected = form
                .category_id
                .and_then(|id| category_ids.iter().position(|c| *c == id));

            let mut form_category_options = vec![SharedString::from("None (auto-categorize)")];
            form_category_options.extend(category_names.iter().cloned());

            let ids_for_form = account_ids.clone();
            let cat_ids_for_form = category_ids.clone();

            let mut modal = Modal::new(if editing {
                "Edit Transaction"
            } else {
                "Add Transaction"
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
            .child(field("Date", &form.date_input))
            .child(field("Description", &form.desc_input))
            .child(field("Amount (USD)", &form.amount_input))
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
                            .child("Account"),
                    )
                    .child(dropdown(
                        "form-account",
                        account_names.clone(),
                        form_account_selected,
                        self.open_dropdown == Some(OpenDropdown::FormAccount),
                        {
                            let this = this.clone();
                            Rc::new(move |cx| {
                                this.update(cx, |v, cx| {
                                    v.toggle_dropdown(OpenDropdown::FormAccount, cx)
                                });
                            })
                        },
                        {
                            let this = this.clone();
                            Rc::new(move |i, window, cx| {
                                let ids = ids_for_form.clone();
                                this.update(cx, |v, cx| {
                                    if let Some(form) = &mut v.form {
                                        form.account_id = ids.get(i).copied();
                                    }
                                    v.open_dropdown = None;
                                    cx.notify();
                                    v.focus_form_primary(window, cx);
                                });
                            })
                        },
                    )),
            )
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
                    .child(dropdown(
                        "form-category",
                        form_category_options,
                        form_category_selected.map(|p| p + 1),
                        self.open_dropdown == Some(OpenDropdown::FormCategory),
                        {
                            let this = this.clone();
                            Rc::new(move |cx| {
                                this.update(cx, |v, cx| {
                                    v.toggle_dropdown(OpenDropdown::FormCategory, cx)
                                });
                            })
                        },
                        {
                            let this = this.clone();
                            Rc::new(move |i, window, cx| {
                                let ids = cat_ids_for_form.clone();
                                this.update(cx, |v, cx| {
                                    if let Some(form) = &mut v.form {
                                        form.category_id = if i == 0 {
                                            None
                                        } else {
                                            ids.get(i - 1).copied()
                                        };
                                    }
                                    v.open_dropdown = None;
                                    cx.notify();
                                    v.focus_form_primary(window, cx);
                                });
                            })
                        },
                    )),
            )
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
                            .child("Type"),
                    )
                    .child(
                        div().flex().gap_2().children(
                            [TransactionType::Expense, TransactionType::Income]
                                .into_iter()
                                .enumerate()
                                .map(|(i, value)| {
                                    let label = value.label();
                                    let selected = form.txn_type == value;
                                    let this = this.clone();
                                    let toggle_selector = match value {
                                        TransactionType::Expense => "toggle:txn-type:expense",
                                        TransactionType::Income => "toggle:txn-type:income",
                                    };
                                    div()
                                        .id(("txn-type", i))
                                        .debug_selector(move || toggle_selector.to_string())
                                        .flex_1()
                                        .text_center()
                                        .text_sm()
                                        .py_2()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .when(selected, |d| {
                                            d.bg(rgb(theme::ACCENT)).text_color(rgb(theme::BG))
                                        })
                                        .when(!selected, |d| {
                                            d.bg(rgb(theme::MANTLE))
                                                .text_color(rgb(theme::TEXT_DIM))
                                                .hover(|s| s.bg(rgb(theme::SURFACE_HOVER)))
                                        })
                                        .on_click(move |_, _, cx| {
                                            this.update(cx, |v, cx| {
                                                if let Some(form) = &mut v.form {
                                                    form.txn_type = value;
                                                }
                                                cx.notify();
                                            });
                                        })
                                        .child(label)
                                }),
                        ),
                    ),
            );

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
                        d.child(
                            Button::new("delete-transaction", "Delete")
                                .variant(ButtonVariant::Danger)
                                .on_click({
                                    let this = this.clone();
                                    move |_, _, cx| {
                                        this.update(cx, |v, cx| v.delete_form(cx));
                                    }
                                }),
                        )
                    })
                    .child(
                        Button::new("cancel-form", "Cancel")
                            .variant(ButtonVariant::Ghost)
                            .on_click({
                                let this = this.clone();
                                move |_, _, cx| {
                                    this.update(cx, |v, cx| v.close_form(cx));
                                }
                            }),
                    )
                    .child(
                        Button::new("save-transaction", "Save")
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

        // --- CSV import modal ----------------------------------------------
        let import_modal = self.import.as_ref().map(|state| {
            let base = Modal::new("Import CSV").width(640.).on_close({
                let this = this.clone();
                move |cx| {
                    this.update(cx, |v, cx| v.close_import(cx));
                }
            });
            match state {
                ImportState::Picking => base.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child("Opening file picker…"),
                ),
                ImportState::Parsing(path) => base.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child(format!("Parsing {}…", path.display())),
                ),
                ImportState::Importing => base.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child("Importing transactions…"),
                ),
                ImportState::Done { inserted, skipped } => base
                    .child(div().text_sm().text_color(rgb(theme::GREEN)).child(format!(
                        "Imported {inserted} transaction{} ({} row{} skipped).",
                        if *inserted == 1 { "" } else { "s" },
                        skipped,
                        if *skipped == 1 { "" } else { "s" },
                    )))
                    .child(
                        div().flex().justify_end().child(
                            Button::new("import-done", "Done")
                                .variant(ButtonVariant::Primary)
                                .on_click({
                                    let this = this.clone();
                                    move |_, _, cx| {
                                        this.update(cx, |v, cx| v.close_import(cx));
                                    }
                                }),
                        ),
                    ),
                ImportState::Failed(message) => base
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::RED))
                            .child(message.clone()),
                    )
                    .child(
                        div().flex().justify_end().child(
                            Button::new("import-failed-close", "Close")
                                .variant(ButtonVariant::Secondary)
                                .on_click({
                                    let this = this.clone();
                                    move |_, _, cx| {
                                        this.update(cx, |v, cx| v.close_import(cx));
                                    }
                                }),
                        ),
                    ),
                ImportState::Mapping(mapping) => {
                    let headers: Vec<SharedString> = mapping.headers.clone();
                    let column_dropdown =
                        |id: &'static str, which: OpenDropdown, selected: Option<usize>| {
                            let this = this.clone();
                            dropdown(
                                id,
                                headers.clone(),
                                selected,
                                self.open_dropdown == Some(which),
                                {
                                    let this = this.clone();
                                    Rc::new(move |cx| {
                                        this.update(cx, |v, cx| v.toggle_dropdown(which, cx));
                                    })
                                },
                                {
                                    let this = this.clone();
                                    Rc::new(move |i, _window, cx| {
                                        this.update(cx, |v, cx| {
                                            if let Some(ImportState::Mapping(m)) = &mut v.import {
                                                match which {
                                                    OpenDropdown::ImportDate => {
                                                        m.date_col = Some(i)
                                                    }
                                                    OpenDropdown::ImportDesc => {
                                                        m.desc_col = Some(i)
                                                    }
                                                    OpenDropdown::ImportAmount => {
                                                        m.amount_col = Some(i)
                                                    }
                                                    _ => {}
                                                }
                                            }
                                            v.open_dropdown = None;
                                            cx.notify();
                                        });
                                    })
                                },
                            )
                        };

                    let import_account_selected = mapping
                        .account_id
                        .and_then(|id| account_ids.iter().position(|a| *a == id));
                    let ids_for_import = account_ids.clone();
                    let invert = mapping.invert_sign;
                    let ready = mapping.date_col.is_some()
                        && mapping.desc_col.is_some()
                        && mapping.amount_col.is_some()
                        && mapping.account_id.is_some();

                    let preview_header = mapping.headers.iter().map(|h| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(h.clone())
                    });
                    let preview_rows = mapping.preview.iter().take(3).map(|row| {
                        div().flex().gap_2().children(row.iter().map(|cell| {
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .child(cell.clone())
                        }))
                    });

                    let mut modal =
                        base.child(div().text_sm().text_color(rgb(theme::TEXT_DIM)).child(
                            format!(
                                "{} — {} rows detected{}",
                                mapping
                                    .path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| "file".to_string()),
                                mapping.total_rows,
                                if mapping.skipped > 0 {
                                    format!(", {} unreadable and skipped", mapping.skipped)
                                } else {
                                    String::new()
                                }
                            ),
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(theme::TEXT_DIM))
                                        .child("Date column"),
                                )
                                .child(column_dropdown(
                                    "import-date",
                                    OpenDropdown::ImportDate,
                                    mapping.date_col,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(theme::TEXT_DIM))
                                        .child("Description column"),
                                )
                                .child(column_dropdown(
                                    "import-desc",
                                    OpenDropdown::ImportDesc,
                                    mapping.desc_col,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(theme::TEXT_DIM))
                                        .child("Amount column (negative = expense)"),
                                )
                                .child(column_dropdown(
                                    "import-amount",
                                    OpenDropdown::ImportAmount,
                                    mapping.amount_col,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(theme::TEXT_DIM))
                                        .child("Import into account"),
                                )
                                .child(dropdown(
                                    "import-account",
                                    account_names.clone(),
                                    import_account_selected,
                                    self.open_dropdown == Some(OpenDropdown::ImportAccount),
                                    {
                                        let this = this.clone();
                                        Rc::new(move |cx| {
                                            this.update(cx, |v, cx| {
                                                v.toggle_dropdown(OpenDropdown::ImportAccount, cx)
                                            });
                                        })
                                    },
                                    {
                                        let this = this.clone();
                                        Rc::new(move |i, _window, cx| {
                                            let ids = ids_for_import.clone();
                                            this.update(cx, |v, cx| {
                                                if let Some(ImportState::Mapping(m)) = &mut v.import
                                                {
                                                    m.account_id = ids.get(i).copied();
                                                }
                                                v.open_dropdown = None;
                                                cx.notify();
                                            });
                                        })
                                    },
                                )),
                        )
                        .child(
                            div()
                                .id("invert-toggle")
                                .debug_selector(|| "invert-toggle".to_string())
                                .flex()
                                .items_center()
                                .gap_2()
                                .cursor_pointer()
                                .on_click({
                                    let this = this.clone();
                                    move |_, _, cx| {
                                        this.update(cx, |v, cx| {
                                            if let Some(ImportState::Mapping(m)) = &mut v.import {
                                                m.invert_sign = !m.invert_sign;
                                            }
                                            cx.notify();
                                        });
                                    }
                                })
                                .child(
                                    div()
                                        .size(px(16.))
                                        .rounded_sm()
                                        .border_1()
                                        .border_color(rgb(theme::BORDER))
                                        .when(invert, |d| d.bg(rgb(theme::ACCENT))),
                                )
                                .child(div().text_sm().child(
                                    "Invert amounts (my bank exports expenses as positive)",
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .bg(rgb(theme::MANTLE))
                                .rounded_md()
                                .p_2()
                                .child(div().flex().gap_2().children(preview_header))
                                .children(preview_rows),
                        );

                    if let Some(error) = &mapping.error {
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
                            .child(
                                Button::new("cancel-import", "Cancel")
                                    .variant(ButtonVariant::Ghost)
                                    .on_click({
                                        let this = this.clone();
                                        move |_, _, cx| {
                                            this.update(cx, |v, cx| v.close_import(cx));
                                        }
                                    }),
                            )
                            .child(
                                Button::new("run-import", "Import")
                                    .variant(ButtonVariant::Primary)
                                    .disabled(!ready)
                                    .on_click({
                                        let this = this.clone();
                                        move |_, _, cx| {
                                            this.update(cx, |v, cx| v.do_import(cx));
                                        }
                                    }),
                            ),
                    )
                }
            }
        });

        div()
            .id("transactions-view")
            .debug_selector(|| "transactions-page".to_string())
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(filter_bar)
            .child(header)
            .child(list_el)
            .children(modal)
            .children(import_modal)
    }
}
