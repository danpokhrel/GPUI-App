use gpui::{Div, SharedString, div, prelude::*, rgb, rgba};

/// Small colored pill showing a category name. `color` is 0xRRGGBB; the badge
/// renders it at ~18% opacity behind the name in the full color.
pub fn category_badge(name: SharedString, color: u32) -> Div {
    div()
        .px_2()
        .py_1()
        .rounded_full()
        .bg(rgba((color << 8) | 0x2e))
        .text_xs()
        .whitespace_nowrap()
        .text_color(rgb(color))
        .child(name)
}

/// Column header cell for the transactions table; shows a sort arrow when the
/// column is active.
pub fn sort_indicator(active: bool, ascending: bool) -> &'static str {
    if !active {
        "↕"
    } else if ascending {
        "↑"
    } else {
        "↓"
    }
}
