//! Reading the history: chronologically for its own page, best first for the command bar.

use super::text::match_expression;
use super::{SqlResult, entry, sql_id};
use rusqlite::{Connection, Params, params};
use solstice_application::ports::storage::{HistoryCursor, HistoryPage, HistoryQuery};
use solstice_domain::ids::ProfileId;
use solstice_domain::library::HistoryEntry;
use solstice_domain::time::Timestamp;

/// Read by [`entry`].
macro_rules! columns {
    () => {
        "SELECT p.id, p.profile, p.url, p.title, p.favicon, p.visited_at, p.visit_count "
    };
}

/// Walks an index and stops after a page.
const LISTING: &str = concat!(
    columns!(),
    "FROM places p
     WHERE p.profile = ?1 AND (p.visited_at, p.id) < (?2, ?3)
     ORDER BY p.visited_at DESC, p.id DESC LIMIT ?4"
);

/// Sorts what matches: fine for a search the user waits for, too slow for each keystroke.
const SEARCH: &str = concat!(
    columns!(),
    "FROM places_text t CROSS JOIN places p ON p.rank = t.rowid
     WHERE places_text MATCH ?1 AND (p.visited_at, p.id) < (?2, ?3)
     ORDER BY p.visited_at DESC, p.id DESC LIMIT ?4"
);

const FAVOURITES: &str = concat!(
    columns!(),
    "FROM places p WHERE p.profile = ?1 ORDER BY p.rank DESC LIMIT ?2"
);

/// The index yields its rows in the wanted order: this stops after `limit` matches, however many
/// there are. CROSS JOIN forbids `SQLite` to start from the other table.
const SUGGESTIONS: &str = concat!(
    columns!(),
    "FROM places_text t CROSS JOIN places p ON p.rank = t.rowid
     WHERE places_text MATCH ?1 ORDER BY t.rowid DESC LIMIT ?2"
);

pub(super) fn search(sql: &Connection, query: &HistoryQuery) -> SqlResult<HistoryPage> {
    let after = query.after.unwrap_or(HistoryCursor {
        visited_at: Timestamp(i64::MAX),
        id: i64::MAX,
    });
    // One more than asked, to know whether something follows.
    let limit = as_limit(query.limit.saturating_add(1));
    let (date, id) = (after.visited_at.0, after.id);
    let mut entries = if query.text.trim().is_empty() {
        entries(
            sql,
            LISTING,
            params![sql_id(query.profile), date, id, limit],
        )?
    } else if let Some(expression) = match_expression(query.profile, &query.text) {
        entries(sql, SEARCH, params![expression, date, id, limit])?
    } else {
        Vec::new()
    };
    let more = entries.len() > query.limit;
    entries.truncate(query.limit);
    let next = entries.last().filter(|_| more).map(|last| HistoryCursor {
        visited_at: last.visited_at,
        id: last.id,
    });
    Ok(HistoryPage { entries, next })
}

pub(super) fn suggest(
    sql: &Connection,
    profile: ProfileId,
    text: &str,
    limit: usize,
) -> SqlResult<Vec<HistoryEntry>> {
    let limit = as_limit(limit);
    if text.trim().is_empty() {
        return entries(sql, FAVOURITES, params![sql_id(profile), limit]);
    }
    match match_expression(profile, text) {
        Some(expression) => entries(sql, SUGGESTIONS, params![expression, limit]),
        None => Ok(Vec::new()),
    }
}

fn entries(sql: &Connection, query: &str, params: impl Params) -> SqlResult<Vec<HistoryEntry>> {
    sql.prepare_cached(query)?
        .query_map(params, entry)?
        .collect()
}

fn as_limit(limit: usize) -> i64 {
    i64::try_from(limit).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::SqliteHistory;

    /// The time a query takes depends on the machine; its plan does not.
    fn plan(query: &str) -> String {
        let history = SqliteHistory::in_memory().unwrap();
        let sql = &history.connection;
        let mut statement = sql.prepare(&format!("EXPLAIN QUERY PLAN {query}")).unwrap();
        for index in 1..=statement.parameter_count() {
            statement.raw_bind_parameter(index, 1).unwrap();
        }
        let mut steps = Vec::new();
        let mut rows = statement.raw_query();
        while let Some(row) = rows.next().unwrap() {
            steps.push(row.get::<_, String>("detail").unwrap());
        }
        steps.join("\n")
    }

    #[test]
    fn queries_made_while_typing_stop_at_the_first_matches() {
        for query in [SUGGESTIONS, FAVOURITES, LISTING] {
            let plan = plan(query);
            assert!(!plan.contains("TEMP B-TREE"), "sorts everything:\n{plan}");
            assert!(!plan.contains("SCAN p"), "reads every place:\n{plan}");
        }
    }

    #[test]
    fn searching_starts_from_the_words_and_finds_each_place_by_its_index() {
        for query in [SUGGESTIONS, SEARCH] {
            let plan = plan(query);
            let first = plan.lines().next().unwrap();
            assert!(first.contains("SCAN t VIRTUAL TABLE"), "{plan}");
            assert!(plan.contains("SEARCH p USING INDEX"), "{plan}");
        }
    }
}
