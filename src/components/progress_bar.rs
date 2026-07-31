use gpui::{App, Window, div, prelude::*, px, relative, rgb};

use crate::theme;

/// Budget progress bar. Color follows the thresholds from the spec unless
/// overridden: green < 80%, yellow < 100%, red ≥ 100%.
#[derive(gpui::IntoElement)]
pub struct ProgressBar {
    ratio: f32,
}

impl ProgressBar {
    pub fn new(ratio: f32) -> Self {
        Self { ratio }
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let color = if self.ratio < 0.8 {
            theme::GREEN
        } else if self.ratio < 1.0 {
            theme::YELLOW
        } else {
            theme::RED
        };
        let fill_ratio = self.ratio.clamp(0.0, 1.0);

        div()
            .w_full()
            .h(px(8.))
            .bg(rgb(theme::BORDER))
            .rounded_full()
            .overflow_hidden()
            .child(
                div()
                    .h_full()
                    .w(relative(fill_ratio))
                    .bg(rgb(color))
                    .rounded_full(),
            )
    }
}
