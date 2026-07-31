use gpui::{AnyElement, App, Window, div, prelude::*, rgb};

use crate::theme;

/// Raised surface container used across all views.
#[derive(gpui::IntoElement)]
pub struct Card {
    children: Vec<AnyElement>,
}

impl Card {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
        }
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element().into_any());
        self
    }
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Card {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .bg(rgb(theme::SURFACE))
            .rounded_lg()
            .border_1()
            .border_color(rgb(theme::BORDER))
            .p_4()
            .children(self.children)
    }
}
