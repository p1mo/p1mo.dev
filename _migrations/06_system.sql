CREATE TABLE IF NOT EXISTS stats_system (
    at   INTEGER PRIMARY KEY,
    rx   REAL NOT NULL,
    tx   REAL NOT NULL,
    disk REAL NOT NULL,
    db   REAL NOT NULL
);

CREATE TABLE IF NOT EXISTS stats_system_hours (
    at   INTEGER PRIMARY KEY,
    rx   REAL NOT NULL,
    tx   REAL NOT NULL,
    disk REAL NOT NULL,
    db   REAL NOT NULL
);
