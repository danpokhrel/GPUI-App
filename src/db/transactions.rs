use anyhow::{Context, Result};
use chrono::NaiveDate;
use rusqlite::{Connection, params};

use crate::models::{NewTransaction, Transaction, TransactionType};

fn parse_date(s: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").with_context(|| format!("invalid date {s:?}"))
}

fn row_to_transaction(row: &rusqlite::Row) -> rusqlite::Result<Transaction> {
    let date_str: String = row.get(3)?;
    let type_str: String = row.get(6)?;
    let date = parse_date(&date_str).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            3,
            rusqlite::types::Type::Text,
            std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{e:#}")).into(),
        )
    })?;
    Ok(Transaction {
        id: row.get(0)?,
        account_id: row.get(1)?,
        category_id: row.get(2)?,
        date,
        description: row.get(4)?,
        amount_cents: row.get(5)?,
        txn_type: TransactionType::from_db(&type_str),
    })
}

pub fn list(conn: &Connection) -> Result<Vec<Transaction>> {
    let mut stmt = conn.prepare(
        "SELECT id, account_id, category_id, date, description, amount_cents, txn_type
         FROM transactions ORDER BY date DESC, id DESC",
    )?;
    let rows = stmt.query_map([], row_to_transaction)?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn create(conn: &Connection, txn: &NewTransaction) -> Result<i64> {
    conn.execute(
        "INSERT INTO transactions (account_id, category_id, date, description, amount_cents, txn_type)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            txn.account_id,
            txn.category_id,
            txn.date.format("%Y-%m-%d").to_string(),
            txn.description,
            txn.amount_cents,
            txn.txn_type.as_str(),
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update(conn: &Connection, id: i64, txn: &NewTransaction) -> Result<()> {
    conn.execute(
        "UPDATE transactions
         SET account_id = ?1, category_id = ?2, date = ?3, description = ?4,
             amount_cents = ?5, txn_type = ?6
         WHERE id = ?7",
        params![
            txn.account_id,
            txn.category_id,
            txn.date.format("%Y-%m-%d").to_string(),
            txn.description,
            txn.amount_cents,
            txn.txn_type.as_str(),
            id,
        ],
    )?;
    Ok(())
}

/// Insert many transactions atomically (used by CSV import).
pub fn create_many(conn: &Connection, txns: &[NewTransaction]) -> Result<usize> {
    let tx = conn.unchecked_transaction()?;
    let mut count = 0;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO transactions (account_id, category_id, date, description, amount_cents, txn_type)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for txn in txns {
            stmt.execute(params![
                txn.account_id,
                txn.category_id,
                txn.date.format("%Y-%m-%d").to_string(),
                txn.description,
                txn.amount_cents,
                txn.txn_type.as_str(),
            ])?;
            count += 1;
        }
    }
    tx.commit()?;
    Ok(count)
}

pub fn delete(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM transactions WHERE id = ?1", [id])?;
    Ok(())
}
