CREATE TABLE IF NOT EXISTS stats_machine (
    at         INTEGER PRIMARY KEY,
    system_cpu REAL NOT NULL,
    system_ram REAL NOT NULL,
    disk_read  REAL NOT NULL,
    disk_write REAL NOT NULL,
    data       INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS stats_machine_hours (
    at         INTEGER PRIMARY KEY,
    system_cpu REAL NOT NULL,
    system_ram REAL NOT NULL,
    disk_read  REAL NOT NULL,
    disk_write REAL NOT NULL,
    data       INTEGER NOT NULL,
    samples    INTEGER NOT NULL
);
