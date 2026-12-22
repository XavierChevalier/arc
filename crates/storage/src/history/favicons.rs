//! Icons of sites, kept until they expire.

use super::SqlResult;
use rusqlite::{Connection, OptionalExtension, params};
use solstice_domain::time::Timestamp;

pub(super) fn find(sql: &Connection, url: &str, now: Timestamp) -> SqlResult<Option<Vec<u8>>> {
    sql.prepare_cached("SELECT bytes FROM favicons WHERE url = ?1 AND expires_at > ?2")?
        .query_row(params![url, now.0], |row| row.get(0))
        .optional()
}

pub(super) fn store(
    sql: &Connection,
    url: &str,
    bytes: &[u8],
    expires_at: Timestamp,
) -> SqlResult<()> {
    sql.prepare_cached(
        "INSERT OR REPLACE INTO favicons (url, bytes, expires_at) VALUES (?1, ?2, ?3)",
    )?
    .execute(params![url, bytes, expires_at.0])?;
    Ok(())
}

pub(super) fn remove_expired(sql: &Connection, now: Timestamp) -> SqlResult<()> {
    sql.prepare_cached("DELETE FROM favicons WHERE expires_at <= ?1")?
        .execute([now.0])?;
    Ok(())
}
