//! Forgetting visits, down to their traces in the index and the icons.

use super::ranking::date_after;
use super::record::set_rank;
use super::{SqlResult, sql_id};
use rusqlite::{Connection, params};
use solstice_application::ports::storage::HistoryDeletion;
use solstice_domain::ids::ProfileId;
use solstice_domain::time::Timestamp;

pub(super) fn delete(
    sql: &Connection,
    profile: ProfileId,
    what: &HistoryDeletion,
) -> SqlResult<()> {
    let profile = sql_id(profile);
    match what {
        HistoryDeletion::Entry(id) => forget(sql, "id = ?2", params![profile, id])?,
        HistoryDeletion::Host(host) => forget(
            sql,
            "(host = ?2 OR substr(host, -length(?2) - 1) = '.' || ?2)",
            params![profile, host.trim_matches('.').to_ascii_lowercase()],
        )?,
        HistoryDeletion::Everything => forget(sql, "?2", params![profile, true])?,
        HistoryDeletion::Range { from, until } => forget_range(sql, profile, *from, *until)?,
    }
    // An icon tells which site was visited.
    sql.execute(
        "DELETE FROM favicons WHERE NOT EXISTS
         (SELECT 1 FROM places WHERE places.favicon = favicons.url)",
        [],
    )?;
    // Deleting only marks words as such; rewriting the index makes them disappear.
    sql.execute_batch("INSERT INTO places_text (places_text) VALUES ('optimize')")
}

/// Visits go with their place.
fn forget(
    sql: &Connection,
    condition: &str,
    params: impl rusqlite::Params + Clone,
) -> SqlResult<()> {
    let places = format!("FROM places WHERE profile = ?1 AND {condition}");
    sql.execute(
        &format!("DELETE FROM places_text WHERE rowid IN (SELECT rank {places})"),
        params.clone(),
    )?;
    sql.execute(&format!("DELETE {places}"), params)?;
    Ok(())
}

fn forget_range(
    sql: &Connection,
    profile: i64,
    from: Timestamp,
    until: Timestamp,
) -> SqlResult<()> {
    const IN_RANGE: &str = "FROM visits WHERE visited_at >= ?2 AND visited_at < ?3
        AND place IN (SELECT id FROM places WHERE profile = ?1)";
    let range = params![profile, from.0, until.0];
    let touched: Vec<i64> = sql
        .prepare(&format!("SELECT DISTINCT place {IN_RANGE}"))?
        .query_map(range, |row| row.get(0))?
        .collect::<SqlResult<_>>()?;
    sql.execute(&format!("DELETE {IN_RANGE}"), range)?;
    for place in touched {
        recount(sql, profile, place)?;
    }
    Ok(())
}

/// Rebuilds what a place derives from its visits, or removes it when none is left.
fn recount(sql: &Connection, profile: i64, place: i64) -> SqlResult<()> {
    let visits: Vec<(i64, u32)> = sql
        .prepare_cached(
            "SELECT visited_at, times FROM visits WHERE place = ?1 ORDER BY visited_at",
        )?
        .query_map([place], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<SqlResult<_>>()?;
    let Some((last, _)) = visits.last() else {
        return forget(sql, "id = ?2", params![profile, place]);
    };
    let count = visits
        .iter()
        .fold(0_u32, |sum, (_, n)| sum.saturating_add(*n));
    sql.prepare_cached("UPDATE places SET visit_count = ?2, visited_at = ?3 WHERE id = ?1")?
        .execute(params![place, count, last])?;
    let date = visits.iter().fold(None, |date, (at, times)| {
        Some(date_after(date, Timestamp(*at), *times))
    });
    set_rank(sql, place, date.unwrap_or_default())
}
