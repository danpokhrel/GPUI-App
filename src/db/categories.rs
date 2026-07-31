use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use crate::models::Category;

pub fn list(conn: &Connection) -> Result<Vec<Category>> {
    let mut stmt =
        conn.prepare("SELECT id, name, parent_id, color FROM categories ORDER BY name")?;
    let rows = stmt.query_map([], |row| {
        Ok(Category {
            id: row.get(0)?,
            name: row.get(1)?,
            parent_id: row.get(2)?,
            color: row.get::<_, i64>(3)? as u32,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn create(conn: &Connection, name: &str, parent_id: Option<i64>, color: u32) -> Result<i64> {
    conn.execute(
        "INSERT INTO categories (name, parent_id, color) VALUES (?1, ?2, ?3)",
        params![name, parent_id, color as i64],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update(
    conn: &Connection,
    id: i64,
    name: &str,
    parent_id: Option<i64>,
    color: u32,
) -> Result<()> {
    conn.execute(
        "UPDATE categories SET name = ?1, parent_id = ?2, color = ?3 WHERE id = ?4",
        params![name, parent_id, color as i64, id],
    )?;
    Ok(())
}

/// Delete a category. Children are re-parented to the deleted category's
/// parent; transactions referencing it get NULL via the foreign key. The
/// re-parenting `UPDATE` and the `DELETE` run in a single transaction so a
/// failure cannot leave children moved to a now-still-existing parent.
pub fn delete(conn: &Connection, id: i64) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    // Read the parent as `Option<i64>` so a NULL `parent_id` (root category)
    // maps to `None` instead of a type error. Only a missing row maps to
    // `None`; any other error (I/O, corruption) propagates.
    let parent: Option<i64> = tx
        .query_row(
            "SELECT parent_id FROM categories WHERE id = ?1",
            [id],
            |row| row.get::<_, Option<i64>>(0),
        )
        .optional()?
        .flatten();
    tx.execute(
        "UPDATE categories SET parent_id = ?1 WHERE parent_id = ?2",
        params![parent, id],
    )?;
    tx.execute("DELETE FROM categories WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(())
}
