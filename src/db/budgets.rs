use anyhow::Result;
use rusqlite::Connection;

use crate::models::Budget;

pub fn list(conn: &Connection) -> Result<Vec<Budget>> {
    let mut stmt = conn.prepare("SELECT id, category_id, amount_cents FROM budgets ORDER BY id")?;
    let rows = stmt.query_map([], |row| {
        Ok(Budget {
            id: row.get(0)?,
            category_id: row.get(1)?,
            amount_cents: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn create(conn: &Connection, category_id: i64, amount_cents: i64) -> Result<i64> {
    conn.execute(
        "INSERT INTO budgets (category_id, amount_cents) VALUES (?1, ?2)",
        (category_id, amount_cents),
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update(conn: &Connection, id: i64, amount_cents: i64) -> Result<()> {
    conn.execute(
        "UPDATE budgets SET amount_cents = ?1 WHERE id = ?2",
        (amount_cents, id),
    )?;
    Ok(())
}

pub fn delete(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM budgets WHERE id = ?1", [id])?;
    Ok(())
}
