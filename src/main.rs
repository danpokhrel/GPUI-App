// Note: WASM is not a supported target for Ledger (rusqlite/bundled SQLite is
// native-only); the attribute below keeps the door open should the storage
// layer ever become platform-abstracted. See DECISIONS.md.
#![cfg_attr(target_family = "wasm", no_main)]

mod app;
mod components;
mod db;
mod import;
mod models;
mod theme;
mod views;

use gpui::{
    App, AppContext, Application, Bounds, Context, Focusable, KeyBinding, Window, WindowBounds,
    WindowOptions, div, prelude::*, px, rgb, size,
};

use crate::app::{AppState, RootView};
use crate::components::form as text_input_actions;
use crate::components::modal as modal_actions;

gpui::actions!(
    ledger,
    [
        NavigateDashboard,
        NavigateTransactions,
        NavigateAccounts,
        NavigateBudgets,
        NavigateCategories,
        NavigateReports,
        NewTransaction,
    ]
);

/// Register all key bindings (TextInput editing + app navigation). Shared
/// between the real app bootstrap and the GUI test harness.
pub(crate) fn register_key_bindings(cx: &mut App) {
    // Key bindings for the TextInput component (active when a TextInput is focused).
    use text_input_actions as ti;
    cx.bind_keys([
        KeyBinding::new("backspace", ti::Backspace, Some("TextInput")),
        KeyBinding::new("delete", ti::Delete, Some("TextInput")),
        KeyBinding::new("left", ti::Left, Some("TextInput")),
        KeyBinding::new("right", ti::Right, Some("TextInput")),
        KeyBinding::new("shift-left", ti::SelectLeft, Some("TextInput")),
        KeyBinding::new("shift-right", ti::SelectRight, Some("TextInput")),
        KeyBinding::new("cmd-a", ti::SelectAll, Some("TextInput")),
        KeyBinding::new("home", ti::Home, Some("TextInput")),
        KeyBinding::new("end", ti::End, Some("TextInput")),
        KeyBinding::new("cmd-left", ti::Home, Some("TextInput")),
        KeyBinding::new("cmd-right", ti::End, Some("TextInput")),
        KeyBinding::new("cmd-c", ti::Copy, Some("TextInput")),
        KeyBinding::new("cmd-v", ti::Paste, Some("TextInput")),
        KeyBinding::new("cmd-x", ti::Cut, Some("TextInput")),
    ]);

    // Modal keyboard: Esc dismisses, Enter submits (or dismisses if no
    // submit handler is wired). Active only while a Modal panel is in the
    // focus path (its `"Modal"` key context), so these don't fire elsewhere.
    cx.bind_keys([
        KeyBinding::new("escape", modal_actions::Dismiss, Some("Modal")),
        KeyBinding::new("enter", modal_actions::Submit, Some("Modal")),
    ]);

    // App-level navigation shortcuts (active whenever the Ledger context is
    // in the focus path, i.e. everywhere in the main window).
    cx.bind_keys([
        KeyBinding::new("cmd-1", NavigateDashboard, Some("Ledger")),
        KeyBinding::new("cmd-2", NavigateTransactions, Some("Ledger")),
        KeyBinding::new("cmd-3", NavigateAccounts, Some("Ledger")),
        KeyBinding::new("cmd-4", NavigateBudgets, Some("Ledger")),
        KeyBinding::new("cmd-5", NavigateCategories, Some("Ledger")),
        KeyBinding::new("cmd-6", NavigateReports, Some("Ledger")),
        KeyBinding::new("cmd-n", NewTransaction, Some("Ledger")),
    ]);
}

fn main() {
    Application::new().run(|cx: &mut App| {
        register_key_bindings(cx);

        let conn = match db::init() {
            Ok(conn) => conn,
            Err(e) => {
                eprintln!("ledger: failed to initialize database: {e:#}");
                let bounds = Bounds::centered(None, size(px(480.), px(200.)), cx);
                let _ = cx.open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        ..Default::default()
                    },
                    |_, cx| {
                        cx.new(|_| FatalError {
                            message: format!("Failed to initialize database:\n{e:#}"),
                        })
                    },
                );
                cx.activate(true);
                return;
            }
        };

        let app_state = cx.new(|_| AppState::new(conn));

        let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("Ledger".into()),
                    appears_transparent: false,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(|cx| RootView::new(app_state.clone(), cx));
                view.focus_handle(cx).focus(window);
                view
            },
        );
        if let Err(e) = window {
            eprintln!("ledger: failed to open window: {e:#}");
            return;
        }
        cx.activate(true);
    });
}

struct FatalError {
    message: String,
}

impl Render for FatalError {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .bg(rgb(theme::BG))
            .justify_center()
            .items_center()
            .p_8()
            .text_color(rgb(theme::RED))
            .child(self.message.clone())
    }
}
