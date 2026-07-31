use std::collections::HashMap;

use anyhow::Result;
use rusqlite::Connection;

use crate::models::{Account, AccountType};

pub fn list(conn: &Connection) -> Result<Vec<Account>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, account_type, starting_balance_cents FROM accounts ORDER BY name",
    )?;
    let rows = stmt.query_map([], |row| {
        let type_str: String = row.get(2)?;
        Ok(Account {
            id: row.get(0)?,
            name: row.get(1)?,
            account_type: AccountType::from_db(&type_str),
            starting_balance_cents: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn create(
    conn: &Connection,
    name: &str,
    account_type: AccountType,
    starting_balance_cents: i64,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO accounts (name, account_type, starting_balance_cents) VALUES (?1, ?2, ?3)",
        (name, account_type.as_str(), starting_balance_cents),
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update(
    conn: &Connection,
    id: i64,
    name: &str,
    account_type: AccountType,
    starting_balance_cents: i64,
) -> Result<()> {
    conn.execute(
        "UPDATE accounts SET name = ?1, account_type = ?2, starting_balance_cents = ?3 WHERE id = ?4",
        (name, account_type.as_str(), starting_balance_cents, id),
    )?;
    Ok(())
}

pub fn delete(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM accounts WHERE id = ?1", [id])?;
    Ok(())
}

/// Current balance per account: starting balance + income − expenses.
pub fn balances(conn: &Connection) -> Result<HashMap<i64, i64>> {
    let mut stmt = conn.prepare(
        "SELECT a.id,
                a.starting_balance_cents
                    + COALESCE(SUM(CASE WHEN t.txn_type = 'income' THEN t.amount_cents
                                        ELSE -t.amount_cents END), 0)
         FROM accounts a
         LEFT JOIN transactions t ON t.account_id = a.id
         GROUP BY a.id",
    )?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<HashMap<_, _>>>()?)
}

/// Number of transactions per account.
pub fn transaction_counts(conn: &Connection) -> Result<HashMap<i64, i64>> {
    let mut stmt =
        conn.prepare("SELECT account_id, COUNT(*) FROM transactions GROUP BY account_id")?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<HashMap<_, _>>>()?)
}
