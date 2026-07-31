use gpui::{App, Window, div, prelude::*, rgb};

use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmountColor {
    /// Green when non-negative, red when negative.
    Auto,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmountSize {
    Sm,
    Base,
    Xl,
    Xl2,
}

/// Currency-formatted amount text.
#[derive(gpui::IntoElement)]
pub struct Amount {
    cents: i64,
    color: AmountColor,
    size: AmountSize,
    show_plus: bool,
}

impl Amount {
    pub fn new(cents: i64) -> Self {
        Self {
            cents,
            color: AmountColor::Auto,
            size: AmountSize::Base,
            show_plus: false,
        }
    }

    pub fn color(mut self, color: AmountColor) -> Self {
        self.color = color;
        self
    }

    pub fn size(mut self, size: AmountSize) -> Self {
        self.size = size;
        self
    }

    /// Prefix positive amounts with "+".
    pub fn show_plus(mut self) -> Self {
        self.show_plus = true;
        self
    }
}

impl RenderOnce for Amount {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let color = match self.color {
            AmountColor::Auto => {
                if self.cents >= 0 {
                    theme::GREEN
                } else {
                    theme::RED
                }
            }
            AmountColor::Neutral => theme::TEXT,
        };

        let mut text = theme::fmt_money(self.cents);
        if self.show_plus && self.cents > 0 {
            text = format!("+{text}");
        }

        let el = div().text_color(rgb(color)).whitespace_nowrap();
        let el = match self.size {
            AmountSize::Sm => el.text_sm(),
            AmountSize::Base => el.text_base(),
            AmountSize::Xl => el.text_xl(),
            AmountSize::Xl2 => el.text_2xl(),
        };
        el.child(text)
    }
}
