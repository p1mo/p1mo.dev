CREATE TABLE IF NOT EXISTS stats_state (
    name  TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS stats_packages (
    registry    TEXT    NOT NULL,
    name        TEXT    NOT NULL,
    version     TEXT    NOT NULL,
    description TEXT    NOT NULL,
    total       INTEGER,
    PRIMARY KEY (registry, name)
);

CREATE TABLE IF NOT EXISTS stats_downloads (
    registry  TEXT    NOT NULL,
    name      TEXT    NOT NULL,
    day       TEXT    NOT NULL,
    downloads INTEGER NOT NULL,
    PRIMARY KEY (registry, name, day)
);
