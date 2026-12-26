CREATE TABLE IF NOT EXISTS stats_samples (
    at      INTEGER PRIMARY KEY,
    website INTEGER NOT NULL,
    park    INTEGER NOT NULL,
    bots    INTEGER NOT NULL,
    cpu     REAL    NOT NULL,
    ram     REAL    NOT NULL
);

CREATE TABLE IF NOT EXISTS stats_hours (
    at      INTEGER PRIMARY KEY,
    website INTEGER NOT NULL,
    park    INTEGER NOT NULL,
    bots    INTEGER NOT NULL,
    cpu     REAL    NOT NULL,
    ram     REAL    NOT NULL,
    samples INTEGER NOT NULL
);

INSERT OR IGNORE INTO stats_hours (at, website, park, bots, cpu, ram, samples)
SELECT at / 3600 * 3600, MAX(website), MAX(park), MAX(bots), AVG(cpu), AVG(ram), COUNT(*) FROM stats_samples GROUP BY at / 3600;
