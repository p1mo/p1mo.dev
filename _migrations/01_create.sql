-- GitHub cache for the references page. Everything here is rebuilt from the GitHub API by src/github.rs,
-- so a table can be dropped at any time and fills itself again with the next sync.

-- one row per repository (repo_id is GitHub's id, so a rename or transfer updates the row instead of adding one)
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
    -- pushed_at the languages and the last commit were read at; they are read again when pushed_at moves on
    details_pushed_at TEXT,
    -- listed: found in the repository list of a configured owner, tracked: named in database/references.json
    listed            INTEGER NOT NULL DEFAULT 0,
    tracked           INTEGER NOT NULL DEFAULT 0,
    synced_at         TEXT    NOT NULL,
    UNIQUE (owner, repo)
);

-- language sizes in bytes (GitHub languages API) per repository
CREATE TABLE IF NOT EXISTS gh_languages (
    repo_id INTEGER NOT NULL REFERENCES gh_repos(repo_id) ON DELETE CASCADE,
    title   TEXT    NOT NULL,
    bytes   INTEGER NOT NULL,
    PRIMARY KEY (repo_id, title)
);

-- commit count per configured owner (commit search, author:<owner>)
CREATE TABLE IF NOT EXISTS gh_owners (
    owner     TEXT    PRIMARY KEY COLLATE NOCASE,
    commits   INTEGER NOT NULL DEFAULT 0,
    synced_at TEXT    NOT NULL
);

-- key/value: synced_at = end of the last sync round in which every request worked
CREATE TABLE IF NOT EXISTS gh_state (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_gh_languages_title ON gh_languages(title);