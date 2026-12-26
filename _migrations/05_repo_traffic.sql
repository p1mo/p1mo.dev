CREATE TABLE IF NOT EXISTS stats_repo_traffic (
    repo    TEXT    NOT NULL,
    kind    TEXT    NOT NULL,
    day     TEXT    NOT NULL,
    count   INTEGER NOT NULL,
    uniques INTEGER NOT NULL,
    PRIMARY KEY (repo, kind, day)
);

CREATE TABLE IF NOT EXISTS stats_referrers (
    repo     TEXT    NOT NULL,
    referrer TEXT    NOT NULL,
    count    INTEGER NOT NULL,
    uniques  INTEGER NOT NULL,
    PRIMARY KEY (repo, referrer)
);
