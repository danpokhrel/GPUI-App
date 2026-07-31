pub mod accounts;
pub mod budgets;
pub mod categories;
pub mod transactions;

use std::path::PathBuf;

use anyhow::{Context, Result};
use chrono::{Datelike, Duration, Local, NaiveDate};
use rusqlite::Connection;

/// Location of the SQLite database file: `~/.ledger/ledger.db`.
pub fn db_path() -> Result<PathBuf> {
    let home = std::env::home_dir().context("could not determine home directory")?;
    Ok(home.join(".ledger").join("ledger.db"))
}

/// Open (creating if necessary) the database, run migrations, and seed sample
/// data when the database is empty.
pub fn init() -> Result<Connection> {
    let path = db_path()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("failed to create data directory {}", dir.display()))?;
    }
    let conn = Connection::open(&path)
        .with_context(|| format!("failed to open database at {}", path.display()))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(&conn)?;
    seed_if_empty(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS accounts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            account_type TEXT NOT NULL,
            starting_balance_cents INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS categories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            parent_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
            color INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS transactions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
            category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
            date TEXT NOT NULL,
            description TEXT NOT NULL,
            amount_cents INTEGER NOT NULL CHECK(amount_cents >= 0),
            txn_type TEXT NOT NULL CHECK(txn_type IN ('income', 'expense'))
        );

        CREATE TABLE IF NOT EXISTS budgets (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            category_id INTEGER NOT NULL UNIQUE REFERENCES categories(id) ON DELETE CASCADE,
            amount_cents INTEGER NOT NULL CHECK(amount_cents >= 0)
        );

        CREATE INDEX IF NOT EXISTS idx_transactions_date ON transactions(date);
        CREATE INDEX IF NOT EXISTS idx_transactions_account ON transactions(account_id);
        CREATE INDEX IF NOT EXISTS idx_transactions_category ON transactions(category_id);
        ",
    )?;
    Ok(())
}

// Literal cents use the `_00` style (e.g. `2_500_00` = $2,500.00) so the
// dollars/cents boundary is readable at a glance; this conflicts with clippy's
// `inconsistent_digit_grouping` lint, which is suppressed here on purpose.
#[allow(clippy::inconsistent_digit_grouping)]
fn seed_if_empty(conn: &Connection) -> Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(());
    }

    let tx = conn.unchecked_transaction()?;

    // --- Categories -------------------------------------------------------
    // (name, parent index in this list, color)
    let categories: [(&str, Option<usize>, u32); 8] = [
        ("Salary", None, 0xa6e3a1),
        ("Food", None, 0xfab387),
        ("Groceries", Some(1), 0xf9e2af),
        ("Dining", Some(1), 0xf5c2e7),
        ("Housing", None, 0x89b4fa),
        ("Transportation", None, 0x94e2d5),
        ("Entertainment", None, 0xcba6f7),
        ("Utilities", None, 0x89dceb),
    ];
    let mut category_ids = Vec::new();
    for (name, parent_idx, color) in categories {
        let parent_id = parent_idx.map(|i| category_ids[i]);
        tx.execute(
            "INSERT INTO categories (name, parent_id, color) VALUES (?1, ?2, ?3)",
            (name, parent_id, color),
        )?;
        category_ids.push(tx.last_insert_rowid());
    }
    let cat = |i: usize| category_ids[i];

    // --- Accounts ----------------------------------------------------------
    let accounts: [(&str, &str, i64); 3] = [
        ("Main Checking", "checking", 2_500_00),
        ("Emergency Savings", "savings", 10_000_00),
        ("Rewards Credit Card", "credit_card", 0),
    ];
    let mut account_ids = Vec::new();
    for (name, kind, start) in accounts {
        tx.execute(
            "INSERT INTO accounts (name, account_type, starting_balance_cents) VALUES (?1, ?2, ?3)",
            (name, kind, start),
        )?;
        account_ids.push(tx.last_insert_rowid());
    }
    let checking = account_ids[0];
    let credit = account_ids[2];

    // --- Transactions ------------------------------------------------------
    let today = Local::now().date_naive();
    let first_of_this_month =
        NaiveDate::from_ymd_opt(today.year(), today.month(), 1).context("invalid current date")?;
    let first_of_last_month = first_of_this_month
        .checked_sub_signed(Duration::days(1))
        .and_then(|d| NaiveDate::from_ymd_opt(d.year(), d.month(), 1))
        .context("invalid previous month")?;
    let ago = |days: i64| today - Duration::days(days);

    // (date, account, description, cents, type, category index)
    let transactions = [
        (
            first_of_this_month,
            checking,
            "Paycheck — Acme Corp",
            5_200_00,
            "income",
            Some(0),
        ),
        (
            first_of_last_month,
            checking,
            "Paycheck — Acme Corp",
            5_200_00,
            "income",
            Some(0),
        ),
        (
            first_of_this_month,
            checking,
            "Rent — Maple St Apartments",
            1_800_00,
            "expense",
            Some(4),
        ),
        (
            first_of_last_month,
            checking,
            "Rent — Maple St Apartments",
            1_800_00,
            "expense",
            Some(4),
        ),
        (
            ago(2),
            credit,
            "Whole Foods Market",
            85_20,
            "expense",
            Some(2),
        ),
        (ago(5), credit, "Trader Joe's", 120_45, "expense", Some(2)),
        (
            ago(9),
            checking,
            "Costco Wholesale",
            67_89,
            "expense",
            Some(2),
        ),
        (ago(12), credit, "Safeway", 95_00, "expense", Some(2)),
        (
            ago(19),
            credit,
            "Whole Foods Market",
            142_30,
            "expense",
            Some(2),
        ),
        (
            ago(26),
            checking,
            "Farmers Market",
            78_55,
            "expense",
            Some(2),
        ),
        (
            ago(1),
            credit,
            "Blue Bottle Coffee",
            12_50,
            "expense",
            Some(3),
        ),
        (ago(3), credit, "Sushi Nakama", 45_50, "expense", Some(3)),
        (ago(7), credit, "Taqueria El Sol", 32_75, "expense", Some(3)),
        (ago(15), credit, "Pizzeria Mozza", 58_20, "expense", Some(3)),
        (
            ago(4),
            credit,
            "Shell Gas Station",
            52_00,
            "expense",
            Some(5),
        ),
        (
            ago(11),
            checking,
            "Clipper Card Reload",
            35_00,
            "expense",
            Some(5),
        ),
        (ago(21), credit, "Chevron", 48_25, "expense", Some(5)),
        (
            ago(6),
            credit,
            "Netflix Subscription",
            15_99,
            "expense",
            Some(6),
        ),
        (
            ago(17),
            credit,
            "Concert — The Fillmore",
            42_00,
            "expense",
            Some(6),
        ),
        (
            ago(8),
            checking,
            "PG&E Electric Bill",
            120_00,
            "expense",
            Some(7),
        ),
    ];

    for (date, account_id, description, cents, txn_type, category_idx) in transactions {
        tx.execute(
            "INSERT INTO transactions (account_id, category_id, date, description, amount_cents, txn_type)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            (
                account_id,
                category_idx.map(cat),
                date.format("%Y-%m-%d").to_string(),
                description,
                cents,
                txn_type,
            ),
        )?;
    }

    // --- Budgets -----------------------------------------------------------
    let budgets: [(usize, i64); 5] = [
        (2, 600_00),   // Groceries
        (3, 250_00),   // Dining
        (4, 1_900_00), // Housing
        (5, 200_00),   // Transportation
        (6, 100_00),   // Entertainment
    ];
    for (category_idx, amount) in budgets {
        tx.execute(
            "INSERT INTO budgets (category_id, amount_cents) VALUES (?1, ?2)",
            (cat(category_idx), amount),
        )?;
    }

    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrate_and_seed() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrate(&conn)?;
        seed_if_empty(&conn)?;

        assert_eq!(accounts::list(&conn)?.len(), 3);
        assert_eq!(categories::list(&conn)?.len(), 8);
        assert_eq!(transactions::list(&conn)?.len(), 20);
        assert_eq!(budgets::list(&conn)?.len(), 5);

        let balances = accounts::balances(&conn)?;
        assert_eq!(balances.len(), 3);
        // Seeding twice must be a no-op.
        seed_if_empty(&conn)?;
        assert_eq!(transactions::list(&conn)?.len(), 20);
        Ok(())
    }
}
