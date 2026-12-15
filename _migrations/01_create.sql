CREATE TABLE IF NOT EXISTS github_repos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    repo_id INTEGER NOT NULL UNIQUE,

    owner TEXT NOT NULL,
    repo TEXT NOT NULL,

    stars INTEGER NOT NULL,
    forks INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS github_commits (
    id INTEGER PRIMARY KEY AUTOINCREMENT,

    owner TEXT NOT NULL UNIQUE,
    commits INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS github_languages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    repo_id INTEGER NOT NULL,

    title TEXT NOT NULL,
    bytes INTEGER NOT NULL,

    FOREIGN KEY (repo_id)
        REFERENCES github_repos(repo_id)
        ON DELETE CASCADE,

    UNIQUE (repo_id, title)
);


CREATE UNIQUE INDEX IF NOT EXISTS idx_github_languages_repo_title
ON github_languages(repo_id, title);