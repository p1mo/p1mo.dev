use sawe::sqlx::{self, Row, SqlitePool};
use serde::Deserialize;

use crate::Error;



const WARN_PERCENT: u64 = 80;
const DISK_WARN_PERCENT: u64 = 85;
const DISK_CRITICAL_PERCENT: u64 = 95;
const CLEANED_UP: u64 = 64 * 1024;
const DAY: f64 = 24.0 * 60.0 * 60.0;



#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    #[default]
    Ok,
    Warn,
    Critical,
}

impl Level {

    fn of(used: u64, warn: u64, critical: u64) -> Self {
        if used >= critical {
            Self::Critical
        } else if used >= warn {
            Self::Warn
        } else {
            Self::Ok
        }
    }

    pub fn database(bytes: u64, limit: u64) -> Self {
        Self::of(bytes, limit / 100 * WARN_PERCENT, limit)
    }

    pub fn disk(used: u64, total: u64) -> Self {
        if total == 0 {
            return Self::Ok;
        }
        Self::of(used, total / 100 * DISK_WARN_PERCENT, total / 100 * DISK_CRITICAL_PERCENT)
    }

}

struct Table {
    name: &'static str,
    column: &'static str,
}

struct Kind {
    name: &'static str,
    label: &'static str,
    tables: &'static [Table],
}

const KINDS: [Kind; 4] = [
    Kind { name: "system", label: "Server and online history", tables: &[
        Table { name: "stats_samples", column: "at" },
        Table { name: "stats_hours", column: "at" },
        Table { name: "stats_system", column: "at" },
        Table { name: "stats_system_hours", column: "at" },
        Table { name: "stats_machine", column: "at" },
        Table { name: "stats_machine_hours", column: "at" },
    ] },
    Kind { name: "visits", label: "Domain visits", tables: &[
        Table { name: "stats_visits", column: "at" },
        Table { name: "stats_visit_hours", column: "at" },
    ] },
    Kind { name: "packages", label: "Package downloads", tables: &[
        Table { name: "stats_downloads", column: "day" },
    ] },
    Kind { name: "repos", label: "GitHub clones and views", tables: &[
        Table { name: "stats_repo_traffic", column: "day" },
    ] },
];

#[derive(Debug, serde::Serialize)]
pub struct Stored {
    pub name: &'static str,
    pub label: &'static str,
    pub rows: u64,
    pub bytes: u64,
    pub oldest: Option<String>,
    pub newest: Option<String>,
}

#[derive(Debug, serde::Serialize)]
pub struct Storage {
    pub total: u64,
    pub kinds: Vec<Stored>,
}

#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct Forecast {
    pub measured: u64,
    pub per_day: u64,
    pub seconds: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct Cleanup {
    #[serde(default)]
    pub from: String,
    pub to: String,
    pub kinds: Vec<String>,
    #[serde(default)]
    pub confirm: bool,
}

#[derive(Debug, serde::Serialize)]
pub struct Cleaned {
    pub rows: u64,
    pub deleted: bool,
    pub kinds: Vec<Counted>,
}

#[derive(Debug, serde::Serialize)]
pub struct Counted {
    pub name: &'static str,
    pub rows: u64,
}



pub fn size(file: &str) -> u64 {
    ["", "-wal", "-shm"]
        .iter()
        .filter_map(|suffix| std::fs::metadata(format!("{file}{suffix}")).ok())
        .map(|found| found.len())
        .sum()
}

pub fn forecast(points: &[(u64, u64)], used: u64, limit: u64) -> Forecast {
    let start = points.windows(2).rposition(|pair| pair[1].1 + CLEANED_UP < pair[0].1).map_or(0, |found| found + 1);
    let points = &points[start..];
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Forecast::default();
    };

    let count = points.len() as f64;
    let mean_at = points.iter().map(|point| (point.0 - first.0) as f64).sum::<f64>() / count;
    let mean_data = points.iter().map(|point| point.1 as f64).sum::<f64>() / count;
    let (covariance, variance) = points.iter().fold((0.0, 0.0), |(covariance, variance), point| {
        let at = (point.0 - first.0) as f64 - mean_at;
        (covariance + at * (point.1 as f64 - mean_data), variance + at * at)
    });
    let per_second = if variance > 0.0 { (covariance / variance).max(0.0) } else { 0.0 };
    let per_day = (per_second * DAY) as u64;

    let seconds = if used >= limit {
        Some(0)
    } else {
        (per_day > 0).then(|| ((limit - used) as f64 / per_second) as u64)
    };

    Forecast { measured: last.0 - first.0, per_day, seconds }
}

pub async fn stored(pool: &SqlitePool) -> Result<Vec<Stored>, Error> {
    let mut kinds = Vec::new();
    for kind in &KINDS {
        let mut rows = 0;
        let mut bytes = 0;
        let mut oldest: Option<String> = None;
        let mut newest: Option<String> = None;
        for table in kind.tables {
            let (first, last) = match table.column {
                "at" => ("date(MIN(at), 'unixepoch')", "date(MAX(at), 'unixepoch')"),
                _ => ("MIN(day)", "MAX(day)"),
            };
            let found = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) AS rows, {first} AS oldest, {last} AS newest FROM {}", table.name)))
                .fetch_one(pool)
                .await?;
            rows += found.try_get::<i64, _>("rows")? as u64;
            bytes += sqlx::query_scalar::<_, i64>("SELECT COALESCE(SUM(pgsize), 0) FROM dbstat WHERE name IN (SELECT name FROM sqlite_schema WHERE tbl_name = ?1)")
                .bind(table.name)
                .fetch_one(pool)
                .await? as u64;
            if let Some(day) = found.try_get::<Option<String>, _>("oldest")? {
                oldest = Some(oldest.map_or(day.clone(), |known| known.min(day)));
            }
            if let Some(day) = found.try_get::<Option<String>, _>("newest")? {
                newest = newest.max(Some(day));
            }
        }
        kinds.push(Stored { name: kind.name, label: kind.label, rows, bytes, oldest, newest });
    }
    Ok(kinds)
}

async fn is_day(pool: &SqlitePool, day: &str) -> Result<bool, Error> {
    let known = sqlx::query_scalar::<_, Option<String>>("SELECT date(?1)").bind(day).fetch_one(pool).await?;
    Ok(known.as_deref() == Some(day))
}

pub async fn clean(pool: &SqlitePool, cleanup: &Cleanup) -> Result<Option<Cleaned>, Error> {
    let from = if cleanup.from.is_empty() { "1970-01-01" } else { &cleanup.from };
    if !is_day(pool, from).await? || !is_day(pool, &cleanup.to).await? || from > cleanup.to.as_str() {
        return Ok(None);
    }

    let mut kinds = Vec::new();
    let mut tx = pool.begin().await?;
    for kind in KINDS.iter().filter(|kind| cleanup.kinds.iter().any(|name| name == kind.name)) {
        let mut rows = 0;
        for table in kind.tables {
            let between = match table.column {
                "at" => "at >= unixepoch(?1) AND at < unixepoch(?2, '+1 day')",
                _ => "day BETWEEN ?1 AND ?2",
            };
            rows += if cleanup.confirm {
                sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {} WHERE {between}", table.name)))
                    .bind(from)
                    .bind(&cleanup.to)
                    .execute(&mut *tx)
                    .await?
                    .rows_affected()
            } else {
                sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM {} WHERE {between}", table.name)))
                    .bind(from)
                    .bind(&cleanup.to)
                    .fetch_one(&mut *tx)
                    .await? as u64
            };
        }
        kinds.push(Counted { name: kind.name, rows });
    }
    tx.commit().await?;
    let rows = kinds.iter().map(|kind| kind.rows).sum();

    if cleanup.confirm && rows > 0 {
        tracing::warn!("stats: deleted {rows} rows from {from} to {}", cleanup.to);
        sqlx::query("VACUUM").execute(pool).await?;
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)").execute(pool).await?;
    }
    Ok(Some(Cleaned { rows, deleted: cleanup.confirm, kinds }))
}



#[cfg(test)]
mod tests {

    use super::*;

    use sawe::tokio;

    #[test]
    fn warns_before_the_limit() {
        let levels = [79, 80, 99, 100].map(|bytes| Level::database(bytes, 100));
        assert_eq!(levels, [Level::Ok, Level::Warn, Level::Warn, Level::Critical]);
        assert_eq!(Level::disk(0, 0), Level::Ok);
        assert_eq!(Level::disk(96, 100), Level::Critical);
    }

    #[test]
    fn estimates_when_the_limit_is_reached() {
        let day = 24 * 60 * 60;
        let growing = [(0, 900_000), (day, 200_000), (2 * day, 300_000), (3 * day, 400_000)];
        let found = forecast(&growing, 400_000, 1_000_000);
        assert_eq!((found.measured, found.per_day, found.seconds), (2 * day, 100_000, Some(6 * day)));
        assert_eq!(forecast(&[(0, 500), (day, 500)], 500, 1000).seconds, None);
        assert_eq!(forecast(&[], 1000, 1000).seconds, None);
        assert_eq!(forecast(&growing, 1_000_000, 1_000_000).seconds, Some(0));
    }

    #[test]
    fn deletes_only_the_chosen_days() {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
            crate::helpers::apply_db_migration(&pool).await.unwrap();
            for day in ["2026-10-01", "2026-11-15", "2026-12-01"] {
                sqlx::query("INSERT INTO stats_downloads VALUES ('npm', 'a', ?1, 1)").bind(day).execute(&pool).await.unwrap();
                sqlx::query("INSERT INTO stats_visits VALUES (unixepoch(?1, '+23 hours'), 'p1mo.dev', 1, 0)").bind(day).execute(&pool).await.unwrap();
            }

            let mut cleanup = Cleanup { from: String::new(), to: "2026-11-15".into(), kinds: vec!["packages".into(), "visits".into()], confirm: false };
            assert_eq!(clean(&pool, &cleanup).await.unwrap().unwrap().rows, 4);

            cleanup.confirm = true;
            assert_eq!(clean(&pool, &cleanup).await.unwrap().unwrap().rows, 4);
            let left: Vec<u64> = stored(&pool).await.unwrap().iter().map(|kind| kind.rows).collect();
            assert_eq!(left, [0, 1, 1, 0]);

            cleanup.to = "tomorrow".into();
            assert!(clean(&pool, &cleanup).await.unwrap().is_none());
        });
    }

}
