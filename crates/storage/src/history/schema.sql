-- One row per address and profile.
CREATE TABLE places (
    -- AUTOINCREMENT: an id shown on screen must never come to mean another page.
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile INTEGER NOT NULL,
    url TEXT NOT NULL,
    host TEXT NOT NULL,
    title TEXT NOT NULL,
    favicon TEXT,
    visit_count INTEGER NOT NULL,
    visited_at INTEGER NOT NULL,
    -- Orders places by frequency and recency; also the row number in places_text, which makes
    -- the best matches of a search come out first without sorting. See ranking.rs.
    rank INTEGER NOT NULL UNIQUE,
    UNIQUE (profile, url)
) STRICT;
CREATE INDEX places_by_date ON places (profile, visited_at DESC, id DESC);
CREATE INDEX places_by_rank ON places (profile, rank DESC);
CREATE INDEX places_by_favicon ON places (favicon);

CREATE TABLE visits (
    id INTEGER PRIMARY KEY,
    place INTEGER NOT NULL REFERENCES places (id) ON DELETE CASCADE,
    visited_at INTEGER NOT NULL,
    -- More than one for imported visits, which come as totals.
    times INTEGER NOT NULL
) STRICT;
CREATE INDEX visits_by_place ON visits (place, visited_at);
CREATE INDEX visits_by_date ON visits (visited_at);

-- An index only: the text itself lives in places.
CREATE VIRTUAL TABLE places_text USING fts5 (
    profile, title, address,
    content = '', contentless_delete = 1,
    prefix = '1 2 3',
    tokenize = "unicode61 remove_diacritics 2"
);

CREATE TABLE favicons (
    url TEXT PRIMARY KEY,
    bytes BLOB NOT NULL,
    expires_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX favicons_by_expiry ON favicons (expires_at);
