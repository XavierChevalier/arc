CREATE TABLE credentials (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile INTEGER NOT NULL,
    origin TEXT NOT NULL,
    username TEXT NOT NULL,
    -- Tied to the three columns above: a password copied to another row does not open.
    sealed_password BLOB NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (profile, origin, username)
) STRICT;

CREATE TABLE protection (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    -- Names the key in the keychain; random, so that two installations never share one.
    vault TEXT NOT NULL,
    -- A known text sealed with the key, to recognise it. Missing until a key exists.
    proof BLOB,
    -- The key sealed with a passphrase. Missing when the keychain holds it.
    salt BLOB,
    sealed_key BLOB
) STRICT;
INSERT INTO protection (only_row, vault) VALUES (1, lower(hex(randomblob(16))));
