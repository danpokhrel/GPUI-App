use std::rc::Rc;

use gpui::{App, ClickEvent, SharedString, Window, div, prelude::*, rgb};

use crate::theme;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

/// Styled button. Click handler is shared via `Rc` so the component stays
/// cheap to build in render passes. The static `id` doubles as a
/// `button:<id>` debug selector for the GUI test harness.
#[derive(gpui::IntoElement)]
pub struct Button {
    id: &'static str,
    label: SharedString,
    variant: ButtonVariant,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: &'static str, label: impl Into<SharedString>) -> Self {
        Self {
            id,
            label: label.into(),
            variant: ButtonVariant::Secondary,
            disabled: false,
            on_click: None,
        }
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let (bg, hover_bg, text) = match self.variant {
            ButtonVariant::Primary => (theme::ACCENT, 0xa5c3fb, theme::BG),
            ButtonVariant::Secondary => (theme::SURFACE, theme::SURFACE_HOVER, theme::TEXT),
            ButtonVariant::Danger => (theme::RED, 0xf5a3ba, theme::BG),
            ButtonVariant::Ghost => (theme::MANTLE, theme::SURFACE, theme::ACCENT),
        };

        let mut el = div()
            .id(self.id)
            .debug_selector(|| format!("button:{}", self.id))
            .flex()
            .items_center()
            .justify_center()
            .px_3()
            .py_2()
            .rounded_md()
            .text_sm()
            .whitespace_nowrap()
            .bg(rgb(bg))
            .text_color(rgb(text));

        if self.disabled {
            el = el.opacity(0.4);
        } else {
            el = el.cursor_pointer().hover(move |s| s.bg(rgb(hover_bg)));
            if let Some(handler) = self.on_click {
                el = el.on_click(move |event, window, cx| handler(event, window, cx));
            }
        }

        el.child(self.label)
    }
}
