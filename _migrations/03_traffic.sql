CREATE TABLE IF NOT EXISTS stats_visits (
    at     INTEGER NOT NULL,
    host   TEXT    NOT NULL,
    guests INTEGER NOT NULL,
    bots   INTEGER NOT NULL,
    PRIMARY KEY (at, host)
);

CREATE TABLE IF NOT EXISTS stats_visit_hours (
    at     INTEGER NOT NULL,
    host   TEXT    NOT NULL,
    guests INTEGER NOT NULL,
    bots   INTEGER NOT NULL,
    PRIMARY KEY (at, host)
);
