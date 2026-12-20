CREATE TABLE IF NOT EXISTS gh_repos (
    repo_id           INTEGER PRIMARY KEY,
    owner             TEXT    NOT NULL COLLATE NOCASE,
    repo              TEXT    NOT NULL COLLATE NOCASE,
    description       TEXT,
    language          TEXT,
    stars             INTEGER NOT NULL DEFAULT 0,
    forks             INTEGER NOT NULL DEFAULT 0,
    archived          INTEGER NOT NULL DEFAULT 0,
    is_fork           INTEGER NOT NULL DEFAULT 0,
    pushed_at         TEXT,
    last_commit_at    TEXT,
    details_pushed_at TEXT,
    listed            INTEGER NOT NULL DEFAULT 0,
    tracked           INTEGER NOT NULL DEFAULT 0,
    synced_at         TEXT    NOT NULL,
    UNIQUE (owner, repo)
);

CREATE TABLE IF NOT EXISTS gh_languages (
    repo_id INTEGER NOT NULL REFERENCES gh_repos(repo_id) ON DELETE CASCADE,
    title   TEXT    NOT NULL,
    bytes   INTEGER NOT NULL,
    PRIMARY KEY (repo_id, title)
);

CREATE TABLE IF NOT EXISTS gh_owners (
    owner     TEXT    PRIMARY KEY COLLATE NOCASE,
    commits   INTEGER NOT NULL DEFAULT 0,
    synced_at TEXT    NOT NULL
);

CREATE TABLE IF NOT EXISTS gh_state (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_gh_languages_title ON gh_languages(title);
