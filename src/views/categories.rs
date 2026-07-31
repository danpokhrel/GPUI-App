use std::collections::HashSet;
use std::rc::Rc;

use gpui::{
    Context, Entity, Focusable, SharedString, Subscription, Window, div, prelude::*, px, rgb,
};

use crate::app::AppState;
use crate::components::button::{Button, ButtonVariant};
use crate::components::form::{TextInput, dropdown, field};
use crate::components::modal::Modal;
use crate::models::Category;
use crate::theme;

struct CategoryForm {
    editing_id: Option<i64>,
    name_input: Entity<TextInput>,
    parent_id: Option<i64>,
    color: u32,
    error: Option<SharedString>,
    /// Two-click delete confirmation (see `request_delete`).
    delete_armed: bool,
}

pub struct CategoriesView {
    app_state: Entity<AppState>,
    form: Option<CategoryForm>,
    parent_dropdown_open: bool,
    _subscription: Subscription,
}

impl CategoriesView {
    pub fn new(app_state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&app_state, |_, _, cx| cx.notify());
        Self {
            app_state,
            form: None,
            parent_dropdown_open: false,
            _subscription: subscription,
        }
    }

    /// All ids that are `id` itself or one of its descendants — these may not
    /// be chosen as a parent (would create a cycle).
    fn descendants_of(categories: &[Category], id: i64) -> HashSet<i64> {
        let mut result = HashSet::from([id]);
        let mut frontier = vec![id];
        while let Some(current) = frontier.pop() {
            for child in categories.iter().filter(|c| c.parent_id == Some(current)) {
                if result.insert(child.id) {
                    frontier.push(child.id);
                }
            }
        }
        result
    }

    /// Flatten the hierarchy into (category, depth) rows, parents before
    /// children, alphabetized within each level.
    fn tree_rows(categories: &[Category]) -> Vec<(Category, usize)> {
        fn walk(
            categories: &[Category],
            parent: Option<i64>,
            depth: usize,
            rows: &mut Vec<(Category, usize)>,
        ) {
            let mut level: Vec<_> = categories
                .iter()
                .filter(|c| c.parent_id == parent)
                .cloned()
                .collect();
            level.sort_by(|a, b| a.name.cmp(&b.name));
            for category in level {
                rows.push((category.clone(), depth));
                walk(categories, Some(category.id), depth + 1, rows);
            }
        }
        let mut rows = Vec::new();
        walk(categories, None, 0, &mut rows);
        rows
    }

    fn open_new_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = CategoryForm {
            editing_id: None,
            name_input: cx
                .new(|cx| TextInput::new("e.g. Groceries", cx).with_debug_name("category-name")),
            parent_id: None,
            color: theme::CATEGORY_PALETTE[3],
            error: None,
            delete_armed: false,
        };
        self.form = Some(form);
        self.parent_dropdown_open = false;
        cx.notify();
        if let Some(form) = &self.form {
            form.name_input.focus_handle(cx).focus(window);
        }
    }

    fn open_edit(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let category = self.app_state.read(cx).category(id).cloned();
        let Some(category) = category else { return };

        let form = CategoryForm {
            editing_id: Some(id),
            name_input: cx
                .new(|cx| TextInput::new("Category name", cx).with_debug_name("category-name")),
            parent_id: category.parent_id,
            color: category.color,
            error: None,
            delete_armed: false,
        };
        form.name_input.update(cx, |input, cx| {
            input.set_content(category.name.clone(), cx);
        });
        self.form = Some(form);
        self.parent_dropdown_open = false;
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

        if name.is_empty() {
            form.error = Some("Name is required.".into());
            self.form = Some(form);
            cx.notify();
            return;
        }

        let result = self
            .app_state
            .update(cx, |state, cx| match form.editing_id {
                Some(id) => state.update_category(id, &name, form.parent_id, form.color, cx),
                None => state.add_category(&name, form.parent_id, form.color, cx),
            });
        if let Err(e) = result {
            form.error = Some(format!("{e:#}").into());
            self.form = Some(form);
        }
        cx.notify();
    }

    fn delete_form(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.form.take() else {
            return;
        };
        if let Some(id) = form.editing_id {
            self.app_state
                .update(cx, |state, cx| state.delete_category(id, cx))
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

impl Render for CategoriesView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let categories = self.app_state.read(cx).categories.clone();
        let rows = Self::tree_rows(&categories);

        let row_els = rows.into_iter().map(|(category, depth)| {
            let id = category.id;
            let this = this.clone();
            let child_count = categories
                .iter()
                .filter(|c| c.parent_id == Some(id))
                .count();
            div()
                .id(("category-row", id as usize))
                .debug_selector(|| format!("category-row:{id}"))
                .flex()
                .items_center()
                .gap_3()
                .py_2()
                .px_3()
                .rounded_md()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(theme::SURFACE)))
                .on_click(move |_, window, cx| {
                    this.update(cx, |v, cx| v.open_edit(id, window, cx));
                })
                .child(div().w(px(depth as f32 * 24.)).flex_shrink_0())
                .child(
                    div()
                        .size(px(12.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(rgb(category.color)),
                )
                .child(div().text_sm().child(category.name.clone()))
                .when(child_count > 0, |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(format!(
                                "({child_count} subcategor{})",
                                if child_count == 1 { "y" } else { "ies" }
                            )),
                    )
                })
        });

        let modal = self.form.as_ref().map(|form| {
            let editing = form.editing_id.is_some();

            // Parent options: every category except self and descendants.
            let excluded: HashSet<i64> = form
                .editing_id
                .map(|id| Self::descendants_of(&categories, id))
                .unwrap_or_default();
            let parent_candidates: Vec<&Category> = categories
                .iter()
                .filter(|c| !excluded.contains(&c.id))
                .collect();
            let mut parent_options = vec![SharedString::from("None (top level)")];
            parent_options.extend(
                parent_candidates
                    .iter()
                    .map(|c| c.display_path(&categories).into()),
            );
            let parent_selected = form
                .parent_id
                .and_then(|pid| parent_candidates.iter().position(|c| c.id == pid))
                .map(|p| p + 1);
            let parent_ids: Vec<i64> = parent_candidates.iter().map(|c| c.id).collect();

            let swatches = theme::CATEGORY_PALETTE
                .iter()
                .enumerate()
                .map(|(i, color)| {
                    let selected = form.color == *color;
                    let this = this.clone();
                    let color = *color;
                    div()
                        .id(("color-swatch", i))
                        .debug_selector(|| format!("color-swatch:{i}"))
                        .size(px(28.))
                        .rounded_full()
                        .bg(rgb(color))
                        .cursor_pointer()
                        .border_2()
                        .border_color(if selected {
                            rgb(theme::TEXT)
                        } else {
                            rgb(theme::SURFACE)
                        })
                        .hover(|s| s.border_color(rgb(theme::ACCENT)))
                        .on_click(move |_, _, cx| {
                            this.update(cx, |v, cx| {
                                if let Some(form) = &mut v.form {
                                    form.color = color;
                                }
                                cx.notify();
                            });
                        })
                });

            let mut modal = Modal::new(if editing {
                "Edit Category"
            } else {
                "Add Category"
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
                            .child("Parent Category"),
                    )
                    .child(dropdown(
                        "category-parent",
                        parent_options,
                        parent_selected,
                        self.parent_dropdown_open,
                        {
                            let this = this.clone();
                            Rc::new(move |cx| {
                                this.update(cx, |v, cx| {
                                    v.parent_dropdown_open = !v.parent_dropdown_open;
                                    cx.notify();
                                });
                            })
                        },
                        {
                            let this = this.clone();
                            Rc::new(move |i, window, cx| {
                                let parent_ids = parent_ids.clone();
                                this.update(cx, |v, cx| {
                                    if let Some(form) = &mut v.form {
                                        form.parent_id = if i == 0 {
                                            None
                                        } else {
                                            parent_ids.get(i - 1).copied()
                                        };
                                    }
                                    v.parent_dropdown_open = false;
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
                            .child("Color"),
                    )
                    .child(div().flex().gap_2().flex_wrap().children(swatches)),
            );

            if editing {
                modal = modal.child(div().text_xs().text_color(rgb(theme::TEXT_DIM)).child(
                    "Deleting re-parents subcategories, un-categorizes its transactions, \
                     and removes any budget set for this category.",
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
                            Button::new("delete-category", delete_label)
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
                        Button::new("cancel-category-form", "Cancel")
                            .variant(ButtonVariant::Ghost)
                            .on_click({
                                let this = this.clone();
                                move |_, _, cx| {
                                    this.update(cx, |v, cx| v.close_form(cx));
                                }
                            }),
                    )
                    .child(
                        Button::new("save-category", "Save")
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
            .id("categories-view")
            .debug_selector(|| "categories-page".to_string())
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
                            .child(div().text_2xl().child("Categories"))
                            .child(
                                Button::new("add-category", "+ Add Category")
                                    .variant(ButtonVariant::Primary)
                                    .on_click({
                                        let this = this.clone();
                                        move |_, window, cx| {
                                            this.update(cx, |v, cx| v.open_new_form(window, cx));
                                        }
                                    }),
                            ),
                    )
                    .child(div().flex().flex_col().gap_1().children(row_els)),
            )
            .children(modal)
    }
}
