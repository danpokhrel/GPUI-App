//! CSV parsing and transaction import logic. Column mapping and parsing
//! arrive in Phase 6; this module already hosts the keyword-based
//! auto-categorization rules shared with the transaction form.

use std::path::Path;

use anyhow::{Context, Result};
use chrono::NaiveDate;

use crate::models::{Category, TransactionType};

/// Keyword rules: when a transaction description contains any keyword, suggest
/// the category whose name matches the rule (case-insensitive substring match
/// against category names). Rules are checked in order; the first hit wins.
const RULES: &[(&[&str], &str)] = &[
    (
        &[
            "grocery",
            "groceries",
            "whole foods",
            "trader joe",
            "safeway",
            "costco",
            "market",
            "supermarket",
        ],
        "groceries",
    ),
    (
        &[
            "restaurant",
            "sushi",
            "pizza",
            "coffee",
            "cafe",
            "taqueria",
            "burger",
            "dining",
            "bakery",
            "bar ",
        ],
        "dining",
    ),
    (
        &["rent", "mortgage", "apartment", "landlord", "housing"],
        "housing",
    ),
    (
        &[
            "gas", "shell", "chevron", "exxon", "uber", "lyft", "transit", "clipper", "parking",
            "fuel",
        ],
        "transportation",
    ),
    (
        &[
            "netflix",
            "spotify",
            "movie",
            "concert",
            "streaming",
            "hulu",
            "disney",
            "game",
            "ticket",
        ],
        "entertainment",
    ),
    (
        &[
            "electric",
            "pg&e",
            "water bill",
            "internet",
            "comcast",
            "utility",
            "utilities",
            "phone bill",
        ],
        "utilities",
    ),
    (
        &["paycheck", "salary", "payroll", "direct deposit", "wage"],
        "salary",
    ),
];

/// Suggest a category for a description using the keyword rules above.
pub fn suggest_category(description: &str, categories: &[Category]) -> Option<i64> {
    let desc = description.to_lowercase();
    for (keywords, category_name) in RULES {
        if keywords.iter().any(|kw| desc.contains(kw))
            && let Some(category) = categories
                .iter()
                .find(|c| c.name.to_lowercase().contains(category_name))
        {
            return Some(category.id);
        }
    }
    None
}

/// Result of scanning a CSV file: headers, a preview, a guessed column
/// mapping, and the number of rows that were skipped because they could not
/// be read (e.g. ragged rows with the wrong number of fields).
pub struct AnalyzedCsv {
    pub headers: Vec<String>,
    pub preview: Vec<Vec<String>>,
    pub total_rows: usize,
    pub skipped: usize,
    pub date_col: Option<usize>,
    pub desc_col: Option<usize>,
    pub amount_col: Option<usize>,
}

/// Scan a CSV file and guess the column mapping from header names.
pub fn analyze(path: &Path) -> Result<AnalyzedCsv> {
    let mut reader = csv::Reader::from_path(path)
        .with_context(|| format!("failed to open {}", path.display()))?;
    let headers: Vec<String> = reader
        .headers()
        .with_context(|| "failed to read CSV headers")?
        .iter()
        .map(|h| h.trim().to_string())
        .collect();

    let mut preview = Vec::new();
    let mut total_rows = 0;
    let mut skipped = 0;
    for record in reader.records() {
        match record {
            Ok(record) => {
                if preview.len() < 5 {
                    preview.push(record.iter().map(|f| f.trim().to_string()).collect());
                }
                total_rows += 1;
            }
            // Skip malformed rows (e.g. wrong number of fields) instead of
            // failing the whole file. Counted in `skipped` so the UI can
            // surface how many rows were ignored.
            Err(_) => skipped += 1,
        }
    }

    let find = |needles: &[&str]| {
        headers.iter().position(|h| {
            let h = h.to_lowercase();
            needles.iter().any(|n| h.contains(n))
        })
    };

    Ok(AnalyzedCsv {
        date_col: find(&["date", "posted"]),
        desc_col: find(&[
            "description",
            "memo",
            "payee",
            "name",
            "narrative",
            "details",
        ]),
        amount_col: find(&["amount", "value", "sum", "total"]),
        headers,
        preview,
        total_rows,
        skipped,
    })
}

/// A fully parsed CSV row ready for insertion.
pub struct ParsedTxn {
    pub date: NaiveDate,
    pub description: String,
    pub amount_cents: i64,
    pub txn_type: TransactionType,
}

/// Parse every row of the CSV using the given column mapping. Negative amounts
/// become expenses, positive amounts income; `invert_sign` flips that
/// convention for banks that export the opposite sign. Returns the parsed
/// transactions plus the number of skipped (unparseable) rows.
pub fn load(
    path: &Path,
    date_col: usize,
    desc_col: usize,
    amount_col: usize,
    invert_sign: bool,
) -> Result<(Vec<ParsedTxn>, usize)> {
    let mut reader = csv::Reader::from_path(path)
        .with_context(|| format!("failed to open {}", path.display()))?;

    let mut parsed = Vec::new();
    let mut skipped = 0;
    for record in reader.records() {
        // A per-record read error (e.g. a ragged row) skips that row rather
        // than aborting the whole import. The same `skipped` counter already
        // covers rows that fail to parse into a transaction.
        let Ok(record) = record else {
            skipped += 1;
            continue;
        };
        let row: Vec<&str> = record.iter().collect();
        let result = (|| {
            let date = parse_date_flexible(row.get(date_col)?)?;
            let description = row.get(desc_col)?.trim().to_string();
            if description.is_empty() {
                return None;
            }
            let mut cents = parse_amount_flexible(row.get(amount_col)?)?;
            if invert_sign {
                cents = -cents;
            }
            if cents == 0 {
                return None;
            }
            let txn_type = if cents < 0 {
                TransactionType::Expense
            } else {
                TransactionType::Income
            };
            Some(ParsedTxn {
                date,
                description,
                amount_cents: cents.abs(),
                txn_type,
            })
        })();
        match result {
            Some(txn) => parsed.push(txn),
            None => skipped += 1,
        }
    }
    Ok((parsed, skipped))
}

/// Try common date formats used by bank CSV exports.
pub fn parse_date_flexible(input: &str) -> Option<NaiveDate> {
    let s = input.trim();
    const FORMATS: &[&str] = &[
        "%Y-%m-%d",
        "%m/%d/%Y",
        "%Y/%m/%d",
        "%m-%d-%Y",
        "%d %b %Y",
        "%b %d, %Y",
        "%b %d %Y",
    ];
    FORMATS
        .iter()
        .find_map(|fmt| NaiveDate::parse_from_str(s, fmt).ok())
}

/// Parse an amount string into signed cents. Handles `$`, thousands commas,
/// leading `+`, and accounting-style `(123.45)` negatives.
pub fn parse_amount_flexible(input: &str) -> Option<i64> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    let (negative, s) = if s.starts_with('(') && s.ends_with(')') {
        (true, &s[1..s.len() - 1])
    } else {
        (s.starts_with('-'), s)
    };
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let value: f64 = cleaned.parse().ok()?;
    let cents = (value.abs() * 100.0).round() as i64;
    Some(if negative { -cents } else { cents })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn categories() -> Vec<Category> {
        vec![
            Category {
                id: 1,
                name: "Salary".into(),
                parent_id: None,
                color: 0,
            },
            Category {
                id: 2,
                name: "Food".into(),
                parent_id: None,
                color: 0,
            },
            Category {
                id: 3,
                name: "Groceries".into(),
                parent_id: Some(2),
                color: 0,
            },
            Category {
                id: 4,
                name: "Dining".into(),
                parent_id: Some(2),
                color: 0,
            },
            Category {
                id: 5,
                name: "Housing".into(),
                parent_id: None,
                color: 0,
            },
        ]
    }

    #[test]
    fn suggests_by_keyword() {
        let cats = categories();
        assert_eq!(suggest_category("Whole Foods Market", &cats), Some(3));
        assert_eq!(suggest_category("SUSHI NAKAMA", &cats), Some(4));
        assert_eq!(suggest_category("Rent — Maple St", &cats), Some(5));
        assert_eq!(suggest_category("Paycheck — Acme", &cats), Some(1));
        assert_eq!(suggest_category("Random stuff", &cats), None);
    }

    #[test]
    fn flexible_dates() {
        let expected = NaiveDate::from_ymd_opt(2026, 7, 15).unwrap();
        assert_eq!(parse_date_flexible("2026-07-15"), Some(expected));
        assert_eq!(parse_date_flexible("07/15/2026"), Some(expected));
        assert_eq!(parse_date_flexible("Jul 15, 2026"), Some(expected));
        assert_eq!(parse_date_flexible("not a date"), None);
    }

    #[test]
    fn analyze_and_load_roundtrip() -> Result<()> {
        let dir = std::env::temp_dir();
        let path = dir.join("ledger_test_import.csv");
        std::fs::write(
            &path,
            "Date,Description,Amount\n\
             2026-07-01,Whole Foods Market,-85.20\n\
             07/02/2026,Paycheck — Acme Corp,\"2,600.00\"\n\
             2026-07-03,Netflix Subscription,(15.99)\n\
             bad row,,
",
        )?;

        let analyzed = analyze(&path)?;
        assert_eq!(analyzed.headers, ["Date", "Description", "Amount"]);
        assert_eq!(analyzed.total_rows, 4);
        assert_eq!(analyzed.date_col, Some(0));
        assert_eq!(analyzed.desc_col, Some(1));
        assert_eq!(analyzed.amount_col, Some(2));

        let (rows, skipped) = load(&path, 0, 1, 2, false)?;
        assert_eq!(rows.len(), 3);
        assert_eq!(skipped, 1);
        assert_eq!(rows[0].txn_type, TransactionType::Expense);
        assert_eq!(rows[0].amount_cents, 85_20);
        assert_eq!(rows[1].txn_type, TransactionType::Income);
        assert_eq!(rows[1].amount_cents, 260_000);
        assert_eq!(rows[2].amount_cents, 15_99);

        // Inverting flips the sign convention.
        let (inverted, _) = load(&path, 0, 1, 2, true)?;
        assert_eq!(inverted[0].txn_type, TransactionType::Income);

        std::fs::remove_file(&path).ok();
        Ok(())
    }

    #[test]
    fn flexible_amounts() {
        assert_eq!(parse_amount_flexible("$1,234.56"), Some(123_456));
        assert_eq!(parse_amount_flexible("-42.00"), Some(-4_200));
        assert_eq!(parse_amount_flexible("(42.00)"), Some(-4_200));
        assert_eq!(parse_amount_flexible("+12.5"), Some(1_250));
        assert_eq!(parse_amount_flexible(""), None);
        assert_eq!(parse_amount_flexible("abc"), None);
    }

    #[test]
    fn ragged_rows_are_skipped_not_aborted() -> Result<()> {
        let dir = std::env::temp_dir();
        let path = dir.join("ledger_test_ragged.csv");
        // Row 2 is ragged (only 1 field). It must be skipped, not abort the file.
        std::fs::write(
            &path,
            "Date,Description,Amount
             2026-07-01,Good Row,-3.50
             ragged-short
             2026-07-02,Second Good,10.00
",
        )?;

        let analyzed = analyze(&path)?;
        assert_eq!(analyzed.total_rows, 2);
        assert_eq!(analyzed.skipped, 1);

        let (rows, skipped) = load(&path, 0, 1, 2, false)?;
        assert_eq!(rows.len(), 2, "both good rows import");
        assert_eq!(skipped, 1, "the ragged row is counted as skipped");
        assert_eq!(rows[0].description, "Good Row");
        assert_eq!(rows[1].description, "Second Good");

        std::fs::remove_file(&path).ok();
        Ok(())
    }
}
