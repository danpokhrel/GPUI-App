use std::rc::Rc;

use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, px, rgb, rgba};

use crate::theme;

gpui::actions!(ledger_modal, [Dismiss, Submit]);

type CloseHandler = Rc<dyn Fn(&mut App)>;

/// Centered modal dialog over a dimmed overlay. The parent view decides when
/// to render it (inside a `.relative().size_full()` container).
///
/// Keyboard: the panel registers a `"Modal"` key context. `escape` triggers
/// `Dismiss` (calls `on_close`); `enter` triggers `Submit` (calls `on_submit`
/// when set, otherwise `on_close`). The bindings are registered in
/// `register_key_bindings`. Key contexts are collected along the rendered
/// ancestor chain of the focused element, so `"Modal"` is active whenever a
/// descendant of the panel (e.g. a `TextInput`) holds focus. Selecting a
/// dropdown option blurs that field, so the view re-focuses a field inside
/// the panel after each in-modal selection to keep `enter`/`escape` reachable.
#[derive(gpui::IntoElement)]
pub struct Modal {
    title: SharedString,
    width: f32,
    children: Vec<AnyElement>,
    on_close: Option<CloseHandler>,
    on_submit: Option<CloseHandler>,
}

impl Modal {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            width: 440.0,
            children: Vec::new(),
            on_close: None,
            on_submit: None,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element().into_any());
        self
    }

    pub fn on_close(mut self, on_close: impl Fn(&mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(on_close));
        self
    }

    /// Submit handler invoked when the user presses `enter` inside the modal.
    /// If unset, `enter` falls back to `on_close`.
    pub fn on_submit(mut self, on_submit: impl Fn(&mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(on_submit));
        self
    }
}

impl RenderOnce for Modal {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let close = self.on_close.clone();
        let mut panel_children = Vec::with_capacity(self.children.len() + 1);
        panel_children.push(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_lg().child(self.title))
                .child(
                    div()
                        .id("modal-close")
                        .debug_selector(|| "modal-close".to_string())
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .text_color(rgb(theme::TEXT_DIM))
                        .hover(|s| s.bg(rgb(theme::SURFACE_HOVER)).text_color(rgb(theme::TEXT)))
                        .when_some(close, |d, close| d.on_click(move |_, _, cx| close(cx)))
                        .child("✕"),
                )
                .into_any(),
        );
        panel_children.extend(self.children);

        // Clone the handlers first; `on_close` is also used by the overlay's
        // click-to-close below.
        let on_close_for_dismiss = self.on_close.clone();
        let on_submit_for_submit = self.on_submit.clone();
        let on_close_for_submit_fallback = self.on_close.clone();

        let mut overlay = div()
            .id("modal-overlay")
            .debug_selector(|| "modal-overlay".to_string())
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(rgba(0x000000aa))
            .flex()
            .items_center()
            .justify_center();

        if let Some(on_close) = self.on_close {
            overlay = overlay.on_click(move |_, _, cx| on_close(cx));
        }

        // `escape`/`enter` are handled at the panel level via the `"Modal"`
        // key context. The overlay (which would also catch the keys via the
        // `Ledger` context) is intentionally left without handlers so the
        // panel's closer-to-focus context wins.
        overlay.child(
            div()
                .id("modal-panel")
                .debug_selector(|| "modal".to_string())
                .key_context("Modal")
                .w(px(self.width))
                .max_w_full()
                .bg(rgb(theme::SURFACE))
                .rounded_lg()
                .border_1()
                .border_color(rgb(theme::BORDER))
                .shadow_lg()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                // Clicks inside the panel must not reach the overlay's close handler.
                .on_click(|_, _, cx| cx.stop_propagation())
                .on_action(move |_: &Dismiss, _window, cx| {
                    if let Some(on_close) = &on_close_for_dismiss {
                        on_close(cx);
                    }
                })
                .on_action(move |_: &Submit, _window, cx| {
                    if let Some(on_submit) = &on_submit_for_submit {
                        on_submit(cx);
                    } else if let Some(on_close) = &on_close_for_submit_fallback {
                        on_close(cx);
                    }
                })
                .children(panel_children),
        )
    }
}
