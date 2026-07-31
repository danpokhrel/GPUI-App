use gpui::{App, Entity, Window, div, prelude::*, px, rgb};

use crate::app::{AppState, Route};
use crate::theme;

/// Fixed left-hand navigation sidebar with the app title, route links, and a
/// balance summary at the bottom.
#[derive(gpui::IntoElement)]
pub struct Sidebar {
    app_state: Entity<AppState>,
}

impl Sidebar {
    pub fn new(app_state: Entity<AppState>) -> Self {
        Self { app_state }
    }
}

impl RenderOnce for Sidebar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (route, net_worth, accounts, balances) = {
            let state = self.app_state.read(cx);
            (
                state.route,
                state.net_worth(),
                state.accounts.clone(),
                state.balances.clone(),
            )
        };

        let nav = Route::all().into_iter().enumerate().map(|(i, item)| {
            let active = item == route;
            let state = self.app_state.clone();
            div()
                .id(("nav", i))
                .debug_selector(|| format!("nav:{}", item.label()))
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .rounded_md()
                .cursor_pointer()
                .when(active, |d| d.bg(rgb(theme::SURFACE)))
                .when(!active, |d| d.hover(|s| s.bg(rgb(theme::SURFACE_HOVER))))
                .on_click(move |_, _, cx| {
                    state.update(cx, |state, cx| state.navigate(item, cx));
                })
                .child(item.icon())
                .child(
                    div()
                        .text_sm()
                        .when(active, |d| d.text_color(rgb(theme::ACCENT)))
                        .when(!active, |d| d.text_color(rgb(theme::TEXT)))
                        .child(item.label()),
                )
        });

        let account_rows = accounts.into_iter().map(|account| {
            let balance = balances.get(&account.id).copied().unwrap_or(0);
            div()
                .id(("sidebar-account", account.id as usize))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(account.account_type.icon())
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(theme::TEXT_DIM))
                                .truncate()
                                .child(account.name),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::TEXT))
                        .whitespace_nowrap()
                        .child(theme::fmt_money(balance)),
                )
        });

        div()
            .w(px(240.))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(theme::MANTLE))
            .border_r_1()
            .border_color(rgb(theme::BORDER))
            .flex()
            .flex_col()
            .p_4()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .pb_4()
                    .child("📒")
                    .child(div().text_xl().text_color(rgb(theme::TEXT)).child("Ledger")),
            )
            .children(nav)
            .child(div().flex_1())
            .child(
                div()
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .pt_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child("Net Worth"),
                    )
                    .child(
                        div()
                            .text_lg()
                            .text_color(if net_worth >= 0 {
                                rgb(theme::GREEN)
                            } else {
                                rgb(theme::RED)
                            })
                            .child(theme::fmt_money(net_worth)),
                    )
                    .children(account_rows),
            )
    }
}
