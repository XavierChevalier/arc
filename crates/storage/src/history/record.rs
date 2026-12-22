//! Adding visits, and keeping the full-text index in step with the places.

use super::ranking::{date_after, date_of, rank};
use super::text::searchable_address;
use super::{SqlResult, sql_id};
use rusqlite::{Connection, OptionalExtension, params};
use solstice_application::ports::storage::{PageDetails, Visit};
use solstice_domain::ids::ProfileId;
use solstice_domain::importing::ImportedVisit;
use solstice_domain::time::{MINUTE, Timestamp};
use url::Url;

/// Reloading a page, or coming back to it at once, is the same visit.
const SAME_VISIT: i64 = 5 * MINUTE;

struct Place {
    id: i64,
    title: String,
    visited_at: Timestamp,
    rank: i64,
}

/// One or more visits to the same address.
struct Arrival<'a> {
    profile: ProfileId,
    url: &'a str,
    title: &'a str,
    at: Timestamp,
    times: u32,
}

pub(super) fn record(sql: &Connection, visit: &Visit) -> SqlResult<()> {
    let known = find(sql, visit.profile, &visit.url)?;
    if let Some(place) = &known
        && visit.at.0.abs_diff(place.visited_at.0) <= SAME_VISIT.unsigned_abs()
    {
        return prolong(sql, place, visit);
    }
    let arrival = Arrival {
        profile: visit.profile,
        url: &visit.url,
        title: &visit.title,
        at: visit.at,
        times: 1,
    };
    add(sql, known, &arrival)
}

/// Bringing the same history twice changes nothing the second time.
pub(super) fn import(sql: &Connection, profile: ProfileId, visit: &ImportedVisit) -> SqlResult<()> {
    let known = find(sql, profile, &visit.url)?;
    if let Some(place) = &known
        && sql
            .prepare_cached("SELECT 1 FROM visits WHERE place = ?1 AND visited_at = ?2")?
            .exists([place.id, visit.visited_at.0])?
    {
        return Ok(());
    }
    let arrival = Arrival {
        profile,
        url: &visit.url,
        title: &visit.title,
        at: visit.visited_at,
        times: visit.visit_count.max(1),
    };
    add(sql, known, &arrival)
}

pub(super) fn describe(
    sql: &Connection,
    profile: ProfileId,
    url: &str,
    details: &PageDetails,
) -> SqlResult<()> {
    let Some(place) = find(sql, profile, url)? else {
        return Ok(());
    };
    if let Some(favicon) = &details.favicon {
        sql.prepare_cached("UPDATE places SET favicon = ?2 WHERE id = ?1")?
            .execute(params![place.id, favicon])?;
    }
    match details.title.as_deref() {
        Some(title) => rename(sql, &place, title),
        None => Ok(()),
    }
}

fn find(sql: &Connection, profile: ProfileId, url: &str) -> SqlResult<Option<Place>> {
    sql.prepare_cached(
        "SELECT id, title, visited_at, rank FROM places WHERE profile = ?1 AND url = ?2",
    )?
    .query_row(params![sql_id(profile), url], |row| {
        Ok(Place {
            id: row.get(0)?,
            title: row.get(1)?,
            visited_at: Timestamp(row.get(2)?),
            rank: row.get(3)?,
        })
    })
    .optional()
}

fn prolong(sql: &Connection, place: &Place, visit: &Visit) -> SqlResult<()> {
    let at = visit.at.max(place.visited_at).0;
    sql.prepare_cached(
        "UPDATE visits SET visited_at = ?2 WHERE id =
         (SELECT id FROM visits WHERE place = ?1 ORDER BY visited_at DESC LIMIT 1)",
    )?
    .execute([place.id, at])?;
    sql.prepare_cached("UPDATE places SET visited_at = ?2 WHERE id = ?1")?
        .execute([place.id, at])?;
    rename(sql, place, &visit.title)
}

fn add(sql: &Connection, known: Option<Place>, arrival: &Arrival<'_>) -> SqlResult<()> {
    let place = match known {
        Some(place) => {
            rename(sql, &place, arrival.title)?;
            let date = date_after(Some(date_of(place.rank)), arrival.at, arrival.times);
            sql.prepare_cached(
                "UPDATE places SET visit_count = min(visit_count + ?2, 4294967295),
                     visited_at = max(visited_at, ?3)
                 WHERE id = ?1",
            )?
            .execute(params![place.id, arrival.times, arrival.at.0])?;
            set_rank(sql, place.id, date)?;
            place.id
        }
        None => insert(sql, arrival)?,
    };
    sql.prepare_cached("INSERT INTO visits (place, visited_at, times) VALUES (?1, ?2, ?3)")?
        .execute(params![place, arrival.at.0, arrival.times])?;
    Ok(())
}

fn insert(sql: &Connection, arrival: &Arrival<'_>) -> SqlResult<i64> {
    let host = Url::parse(arrival.url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default();
    // The rank depends on the id, which is known only afterwards. Every real rank is positive.
    let id = sql
        .prepare_cached(
            "INSERT INTO places (profile, url, host, title, visit_count, visited_at, rank)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, -1) RETURNING id",
        )?
        .query_row(
            params![
                sql_id(arrival.profile),
                arrival.url,
                host,
                arrival.title,
                arrival.times,
                arrival.at.0
            ],
            |row| row.get(0),
        )?;
    set_rank(sql, id, date_after(None, arrival.at, arrival.times))?;
    Ok(id)
}

/// Pages often start without a title: an empty one never replaces a real one.
fn rename(sql: &Connection, place: &Place, title: &str) -> SqlResult<()> {
    if title.is_empty() || title == place.title {
        return Ok(());
    }
    sql.prepare_cached("UPDATE places SET title = ?2 WHERE id = ?1")?
        .execute(params![place.id, title])?;
    unindex(sql, place.rank)?;
    index(sql, place.id)
}

/// Moves the place, and its entry in the full-text index, to where `date` puts it.
pub(super) fn set_rank(sql: &Connection, place: i64, date: i64) -> SqlResult<()> {
    let old: i64 = sql
        .prepare_cached("SELECT rank FROM places WHERE id = ?1")?
        .query_row([place], |row| row.get(0))?;
    unindex(sql, old)?;
    let mut taken = sql.prepare_cached("SELECT 1 FROM places WHERE rank = ?1 AND id <> ?2")?;
    let mut new = rank(date, place);
    while taken.exists([new, place])? {
        new += 1;
    }
    sql.prepare_cached("UPDATE places SET rank = ?2 WHERE id = ?1")?
        .execute([place, new])?;
    index(sql, place)
}

fn unindex(sql: &Connection, rank: i64) -> SqlResult<()> {
    sql.prepare_cached("DELETE FROM places_text WHERE rowid = ?1")?
        .execute([rank])?;
    Ok(())
}

fn index(sql: &Connection, place: i64) -> SqlResult<()> {
    let (rank, profile, title, url): (i64, i64, String, String) = sql
        .prepare_cached("SELECT rank, profile, title, url FROM places WHERE id = ?1")?
        .query_row([place], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?;
    sql.prepare_cached(
        "INSERT INTO places_text (rowid, profile, title, address) VALUES (?1, ?2, ?3, ?4)",
    )?
    .execute(params![
        rank,
        profile.to_string(),
        title,
        searchable_address(&url)
    ])?;
    Ok(())
}
