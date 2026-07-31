//! Catppuccin-Mocha-inspired dark theme constants and formatting helpers.

/// Window background.
pub const BG: u32 = 0x1e1e2e;
/// Sidebar / recessed background.
pub const MANTLE: u32 = 0x181825;
/// Card / raised surface.
pub const SURFACE: u32 = 0x313244;
/// Hover state for interactive surfaces.
pub const SURFACE_HOVER: u32 = 0x45475a;
/// Subtle borders and dividers.
pub const BORDER: u32 = 0x45475a;
/// Primary text.
pub const TEXT: u32 = 0xcdd6f4;
/// Secondary / dimmed text.
pub const TEXT_DIM: u32 = 0xa6adc8;
/// Accent (links, active nav, primary buttons).
pub const ACCENT: u32 = 0x89b4fa;
/// Income / positive amounts / on-track budgets.
pub const GREEN: u32 = 0xa6e3a1;
/// Expenses / negative amounts / over-budget.
pub const RED: u32 = 0xf38ba8;
/// Warning (budgets approaching their limit).
pub const YELLOW: u32 = 0xf9e2af;
/// Secondary accent.
pub const PEACH: u32 = 0xfab387;

/// Preset category badge colors offered by the color picker.
pub const CATEGORY_PALETTE: [u32; 10] = [
    0xf38ba8, 0xfab387, 0xf9e2af, 0xa6e3a1, 0x94e2d5, 0x89dceb, 0x89b4fa, 0xcba6f7, 0xf5c2e7,
    0xb4befe,
];

/// Format integer cents as `$1,234.56`; negatives render as `-$1,234.56`.
pub fn fmt_money(cents: i64) -> String {
    let negative = cents < 0;
    let abs = cents.unsigned_abs();
    let dollars = abs / 100;
    let frac = abs % 100;

    // Insert thousands separators.
    let digits = dollars.to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }

    format!(
        "{}${}.{:02}",
        if negative { "-" } else { "" },
        grouped,
        frac
    )
}

/// Short month name, e.g. `Jul`.
pub fn month_abbr(month: u32) -> &'static str {
    const NAMES: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    NAMES
        .get(month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("?")
}

/// Format a month as `Jul 2026`.
pub fn month_label(year: i32, month: u32) -> String {
    format!("{} {year}", month_abbr(month))
}

#[cfg(test)]
#[allow(clippy::inconsistent_digit_grouping)]
mod tests {
    use super::*;

    #[test]
    fn money_formatting() {
        assert_eq!(fmt_money(0), "$0.00");
        assert_eq!(fmt_money(5), "$0.05");
        assert_eq!(fmt_money(123_45), "$123.45");
        assert_eq!(fmt_money(1_234_567_89), "$1,234,567.89");
        assert_eq!(fmt_money(-42_00), "-$42.00");
    }
}
