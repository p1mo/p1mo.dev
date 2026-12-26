use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sawe::sqlx::{self, Row, SqlitePool};
use sawe::tokio;

use crate::Error;
use crate::config::Packages;
use crate::usage::Monitor;

use super::auth::Auth;
use super::packages::{self, Listed};
use super::repo_traffic::{self, RepoTraffic};
use super::state;
use super::storage::{self, Cleaned, Cleanup, Forecast, Level, Storage};
use super::traffic::{self, Traffic};



const EVERY: Duration = Duration::from_secs(5);
const PER_MINUTE: usize = 12;
const RECENT: usize = 60 * PER_MINUTE;
const SAVE_EVERY: u64 = 3;
pub const STORED: u64 = 30 * 24 * 60 * 60;
pub const HOUR: u64 = 60 * 60;
pub const ALL: u64 = u64::MAX;
const ALL_POINTS: u64 = 180;
const FORECAST_OVER: u64 = 7 * 24 * HOUR;
const LIVE_DATA: &str = "(SELECT (page_count - freelist_count) * page_size FROM pragma_page_count(), pragma_freelist_count(), pragma_page_size())";



#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub seconds: u64,
    pub step: u64,
}

impl Range {

    pub fn named(name: &str) -> Self {
        let (seconds, step) = match name {
            "5m" => (5 * 60, 5),
            "6h" => (6 * 60 * 60, 3 * 60),
            "24h" => (24 * 60 * 60, 10 * 60),
            "7d" => (7 * 24 * 60 * 60, 60 * 60),
            "30d" => (STORED, 4 * 60 * 60),
            "all" => (ALL, HOUR),
            _ => (60 * 60, 30),
        };
        Self { seconds, step }
    }

    fn is_recent(self) -> bool {
        self.seconds <= HOUR
    }

    pub fn spread(span: u64) -> u64 {
        span.div_ceil(ALL_POINTS * HOUR).max(1) * HOUR
    }

}

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Sample {
    pub at: u64,
    pub website: usize,
    pub park: usize,
    pub bots: usize,
    pub cpu: f32,
    pub ram: f32,
    pub rx: f32,
    pub tx: f32,
    pub disk: f32,
    pub db: f32,
    pub system_cpu: f32,
    pub system_ram: f32,
    pub disk_read: f32,
    pub disk_write: f32,
}

impl Sample {

    pub fn take(monitor: &Monitor) -> Self {
        let online = monitor.online();
        let usage = monitor.get();
        Self {
            at: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs()),
            website: online.website,
            park: online.park,
            bots: online.bots,
            cpu: usage.cpu_usage_normalized(),
            ram: usage.ram_used as f32 / (1024.0 * 1024.0),
            rx: usage.net_in as f32 / 1024.0,
            tx: usage.net_out as f32 / 1024.0,
            disk: usage.disk_used as f32 / (1024.0 * 1024.0 * 1024.0),
            db: 0.0,
            system_cpu: usage.system_cpu,
            system_ram: usage.system_ram as f32 / (1024.0 * 1024.0),
            disk_read: usage.disk_read as f32 / 1024.0,
            disk_write: usage.disk_write as f32 / 1024.0,
        }
    }

}

fn merge(samples: &[Sample], at: u64) -> Sample {
    let count = samples.len().max(1) as f32;
    Sample {
        at,
        website: samples.iter().map(|sample| sample.website).max().unwrap_or(0),
        park: samples.iter().map(|sample| sample.park).max().unwrap_or(0),
        bots: samples.iter().map(|sample| sample.bots).max().unwrap_or(0),
        cpu: samples.iter().map(|sample| sample.cpu).sum::<f32>() / count,
        ram: samples.iter().map(|sample| sample.ram).sum::<f32>() / count,
        rx: samples.iter().map(|sample| sample.rx).sum::<f32>() / count,
        tx: samples.iter().map(|sample| sample.tx).sum::<f32>() / count,
        disk: samples.iter().map(|sample| sample.disk).fold(0.0, f32::max),
        db: samples.iter().map(|sample| sample.db).fold(0.0, f32::max),
        system_cpu: samples.iter().map(|sample| sample.system_cpu).sum::<f32>() / count,
        system_ram: samples.iter().map(|sample| sample.system_ram).sum::<f32>() / count,
        disk_read: samples.iter().map(|sample| sample.disk_read).sum::<f32>() / count,
        disk_write: samples.iter().map(|sample| sample.disk_write).sum::<f32>() / count,
    }
}

fn buckets(samples: &[Sample], step: u64) -> Vec<Sample> {
    samples
        .chunk_by(|first, second| first.at / step == second.at / step)
        .map(|chunk| merge(chunk, chunk[0].at / step * step))
        .collect()
}

#[derive(Debug, Clone)]
pub struct History {
    recent: Arc<Mutex<VecDeque<Sample>>>,
    pool: SqlitePool,
    hosts: Arc<Vec<String>>,
    file: &'static str,
    limit: u64,
    level: Arc<Mutex<Level>>,
}

impl History {

    pub fn new(pool: SqlitePool, hosts: Vec<String>, file: &'static str, limit: u64) -> Self {
        Self { recent: Arc::default(), pool, hosts: Arc::new(hosts), file, limit, level: Arc::default() }
    }

    pub fn database(&self) -> (u64, u64) {
        (storage::size(self.file), self.limit)
    }

    pub async fn storage(&self) -> Result<Storage, Error> {
        Ok(Storage { total: self.database().0, kinds: storage::stored(&self.pool).await? })
    }

    pub async fn forecast(&self) -> Result<Forecast, Error> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        let points = sqlx::query_as::<_, (i64, i64)>("SELECT at, data FROM stats_machine_hours WHERE at >= ?1 ORDER BY at")
            .bind(now.saturating_sub(FORECAST_OVER) as i64)
            .fetch_all(&self.pool)
            .await?;
        let (bytes, limit) = self.database();
        let points: Vec<(u64, u64)> = points.into_iter().map(|(at, data)| (at as u64, data as u64)).collect();
        Ok(storage::forecast(&points, bytes, limit))
    }

    pub async fn clean(&self, cleanup: &Cleanup) -> Result<Option<Cleaned>, Error> {
        storage::clean(&self.pool, cleanup).await
    }

    fn sample(&self, monitor: &Monitor) -> Sample {
        Sample { db: self.database().0 as f32 / (1024.0 * 1024.0), ..Sample::take(monitor) }
    }

    fn watch_size(&self) {
        let (bytes, limit) = self.database();
        let level = Level::database(bytes, limit);
        let mut known = self.level.lock().unwrap_or_else(|e| e.into_inner());
        if level != *known && level != Level::Ok {
            tracing::warn!("stats: database uses {} MiB of its {} MiB limit, delete old data on the System tab", bytes / (1024 * 1024), limit / (1024 * 1024));
        }
        *known = level;
    }

    pub async fn traffic(&self, range: Range) -> Result<Traffic, Error> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        traffic::read(&self.pool, &self.hosts, range, now).await
    }

    pub async fn restore_state(&self, auth: &Auth) {
        if let Err(e) = state::restore(&self.pool, auth).await {
            tracing::warn!("stats: saved state not loaded: {e}");
        }
    }

    pub async fn save_state(&self, auth: &Auth) {
        if let Err(e) = traffic::flush(&self.pool, &self.hosts).await {
            tracing::warn!("stats: visits not stored: {e}");
        }
        if let Err(e) = state::save(&self.pool, auth).await {
            tracing::warn!("stats: state not saved: {e}");
        }
    }

    pub fn sync_packages(&self, owners: Packages) {
        packages::sync(self.pool.clone(), owners);
    }

    pub async fn packages(&self) -> Result<Vec<Listed>, Error> {
        packages::list(&self.pool).await
    }

    pub fn sync_repo_traffic(&self) {
        repo_traffic::sync(self.pool.clone());
    }

    pub async fn repo_traffic(&self) -> Result<RepoTraffic, Error> {
        repo_traffic::read(&self.pool).await
    }

    pub fn run(&self, monitor: Monitor, auth: Auth) {
        let history = self.clone();
        tokio::spawn(async move {
            history.restore().await;
            tokio::time::sleep(Duration::from_secs(2)).await;
            let mut minute = Vec::with_capacity(PER_MINUTE);
            let mut ticks = 0;
            loop {
                ticks += 1;
                if ticks % SAVE_EVERY == 0 {
                    history.save_state(&auth).await;
                }
                let sample = history.sample(&monitor);
                history.push(sample);
                history.watch_size();
                if let Err(e) = traffic::flush(&history.pool, &history.hosts).await {
                    tracing::warn!("stats: visits not stored: {e}");
                }
                minute.push(sample);
                if minute.len() == PER_MINUTE {
                    if let Err(e) = history.store(merge(&minute, sample.at)).await {
                        tracing::warn!("stats: sample not stored: {e}");
                    }
                    minute.clear();
                }
                tokio::time::sleep(EVERY).await;
            }
        });
    }

    async fn restore(&self) {
        let hour = Range::named("1h");
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        match self.stored(Range { step: 60, ..hour }, now.saturating_sub(hour.seconds)).await {
            Ok(samples) => samples.into_iter().for_each(|sample| self.push(sample)),
            Err(e) => tracing::warn!("stats: stored samples not loaded: {e}"),
        }
    }

    fn push(&self, sample: Sample) {
        let mut recent = self.recent.lock().unwrap_or_else(|e| e.into_inner());
        if recent.len() >= RECENT {
            recent.pop_front();
        }
        recent.push_back(sample);
    }

    async fn store(&self, sample: Sample) -> Result<(), Error> {
        sqlx::query("INSERT OR REPLACE INTO stats_samples (at, website, park, bots, cpu, ram) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")
            .bind(sample.at as i64)
            .bind(sample.website as i64)
            .bind(sample.park as i64)
            .bind(sample.bots as i64)
            .bind(sample.cpu)
            .bind(sample.ram)
            .execute(&self.pool)
            .await?;
        sqlx::query("INSERT INTO stats_hours (at, website, park, bots, cpu, ram, samples) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1) ON CONFLICT (at) DO UPDATE SET website = MAX(website, excluded.website), park = MAX(park, excluded.park), bots = MAX(bots, excluded.bots), cpu = (cpu * samples + excluded.cpu) / (samples + 1), ram = (ram * samples + excluded.ram) / (samples + 1), samples = samples + 1")
            .bind((sample.at / HOUR * HOUR) as i64)
            .bind(sample.website as i64)
            .bind(sample.park as i64)
            .bind(sample.bots as i64)
            .bind(sample.cpu)
            .bind(sample.ram)
            .execute(&self.pool)
            .await?;
        sqlx::query("INSERT OR REPLACE INTO stats_system (at, rx, tx, disk, db) VALUES (?1, ?2, ?3, ?4, ?5)")
            .bind(sample.at as i64)
            .bind(sample.rx)
            .bind(sample.tx)
            .bind(sample.disk)
            .bind(sample.db)
            .execute(&self.pool)
            .await?;
        sqlx::query("INSERT INTO stats_system_hours (at, rx, tx, disk, db) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (at) DO UPDATE SET rx = (rx + excluded.rx) / 2, tx = (tx + excluded.tx) / 2, disk = excluded.disk, db = excluded.db")
            .bind((sample.at / HOUR * HOUR) as i64)
            .bind(sample.rx)
            .bind(sample.tx)
            .bind(sample.disk)
            .bind(sample.db)
            .execute(&self.pool)
            .await?;
        sqlx::query(sqlx::AssertSqlSafe(format!("INSERT OR REPLACE INTO stats_machine (at, system_cpu, system_ram, disk_read, disk_write, data) VALUES (?1, ?2, ?3, ?4, ?5, {LIVE_DATA})")))
            .bind(sample.at as i64)
            .bind(sample.system_cpu)
            .bind(sample.system_ram)
            .bind(sample.disk_read)
            .bind(sample.disk_write)
            .execute(&self.pool)
            .await?;
        sqlx::query(sqlx::AssertSqlSafe(format!("INSERT INTO stats_machine_hours (at, system_cpu, system_ram, disk_read, disk_write, data, samples) VALUES (?1, ?2, ?3, ?4, ?5, {LIVE_DATA}, 1) ON CONFLICT (at) DO UPDATE SET system_cpu = (system_cpu * samples + excluded.system_cpu) / (samples + 1), system_ram = (system_ram * samples + excluded.system_ram) / (samples + 1), disk_read = (disk_read * samples + excluded.disk_read) / (samples + 1), disk_write = (disk_write * samples + excluded.disk_write) / (samples + 1), data = excluded.data, samples = samples + 1")))
            .bind((sample.at / HOUR * HOUR) as i64)
            .bind(sample.system_cpu)
            .bind(sample.system_ram)
            .bind(sample.disk_read)
            .bind(sample.disk_write)
            .execute(&self.pool)
            .await?;
        for table in ["DELETE FROM stats_samples WHERE at < ?1", "DELETE FROM stats_system WHERE at < ?1", "DELETE FROM stats_machine WHERE at < ?1"] {
            sqlx::query(table)
                .bind(sample.at.saturating_sub(STORED) as i64)
                .execute(&self.pool)
                .await?;
        }
        Ok(())
    }

    async fn stored(&self, range: Range, since: u64) -> Result<Vec<Sample>, Error> {
        let rows = sqlx::query("SELECT s.at / ?1 * ?1 AS bucket, MAX(website) AS website, MAX(park) AS park, MAX(bots) AS bots, AVG(cpu) AS cpu, AVG(ram) AS ram, COALESCE(AVG(rx), 0.0) AS rx, COALESCE(AVG(tx), 0.0) AS tx, COALESCE(MAX(disk), 0.0) AS disk, COALESCE(MAX(db), 0.0) AS db, COALESCE(AVG(system_cpu), 0.0) AS system_cpu, COALESCE(AVG(system_ram), 0.0) AS system_ram, COALESCE(AVG(disk_read), 0.0) AS disk_read, COALESCE(AVG(disk_write), 0.0) AS disk_write FROM stats_samples s LEFT JOIN stats_system y ON y.at = s.at LEFT JOIN stats_machine m ON m.at = s.at WHERE s.at >= ?2 GROUP BY bucket ORDER BY bucket")
            .bind(range.step as i64)
            .bind(since as i64)
            .fetch_all(&self.pool)
            .await?;

        Self::samples(&rows)
    }

    async fn all_time(&self, now: u64) -> Result<Vec<Sample>, Error> {
        let first = sqlx::query_scalar::<_, Option<i64>>("SELECT MIN(at) FROM stats_hours").fetch_one(&self.pool).await?;
        let step = Range::spread(first.map_or(0, |first| now.saturating_sub(first as u64)));
        let rows = sqlx::query("SELECT h.at / ?1 * ?1 AS bucket, MAX(website) AS website, MAX(park) AS park, MAX(bots) AS bots, SUM(cpu * samples) / SUM(samples) AS cpu, SUM(ram * samples) / SUM(samples) AS ram, COALESCE(AVG(rx), 0.0) AS rx, COALESCE(AVG(tx), 0.0) AS tx, COALESCE(MAX(disk), 0.0) AS disk, COALESCE(MAX(db), 0.0) AS db, COALESCE(AVG(system_cpu), 0.0) AS system_cpu, COALESCE(AVG(system_ram), 0.0) AS system_ram, COALESCE(AVG(disk_read), 0.0) AS disk_read, COALESCE(AVG(disk_write), 0.0) AS disk_write FROM stats_hours h LEFT JOIN stats_system_hours y ON y.at = h.at LEFT JOIN stats_machine_hours m ON m.at = h.at GROUP BY bucket ORDER BY bucket")
            .bind(step as i64)
            .fetch_all(&self.pool)
            .await?;

        Self::samples(&rows)
    }

    fn samples(rows: &[sqlx::sqlite::SqliteRow]) -> Result<Vec<Sample>, Error> {
        rows.iter().map(|row| Ok(Sample {
            at: row.try_get::<i64, _>("bucket")? as u64,
            website: row.try_get::<i64, _>("website")? as usize,
            park: row.try_get::<i64, _>("park")? as usize,
            bots: row.try_get::<i64, _>("bots")? as usize,
            cpu: row.try_get::<f64, _>("cpu")? as f32,
            ram: row.try_get::<f64, _>("ram")? as f32,
            rx: row.try_get::<f64, _>("rx")? as f32,
            tx: row.try_get::<f64, _>("tx")? as f32,
            disk: row.try_get::<f64, _>("disk")? as f32,
            db: row.try_get::<f64, _>("db")? as f32,
            system_cpu: row.try_get::<f64, _>("system_cpu")? as f32,
            system_ram: row.try_get::<f64, _>("system_ram")? as f32,
            disk_read: row.try_get::<f64, _>("disk_read")? as f32,
            disk_write: row.try_get::<f64, _>("disk_write")? as f32,
        })).collect()
    }

    pub async fn until_now(&self, monitor: &Monitor, range: Range) -> Result<Vec<Sample>, Error> {
        let now = self.sample(monitor);
        let since = now.at.saturating_sub(range.seconds);

        if range.is_recent() {
            let mut samples: Vec<Sample> = self.recent.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|sample| sample.at >= since).copied().collect();
            samples.push(now);
            return Ok(buckets(&samples, range.step));
        }

        let mut samples = match range.seconds {
            ALL => self.all_time(now.at).await?,
            _ => self.stored(range, since).await?,
        };
        if samples.is_empty() {
            samples.push(now);
        }
        Ok(samples)
    }

}



#[cfg(test)]
mod tests {

    use super::*;

    fn sample(at: u64, website: usize, cpu: f32) -> Sample {
        Sample { at, website, park: 0, bots: 0, cpu, ram: 0.0, rx: 0.0, tx: 0.0, disk: 0.0, db: 0.0, system_cpu: 0.0, system_ram: 0.0, disk_read: 0.0, disk_write: 0.0 }
    }

    #[test]
    fn buckets_keep_peaks_and_average_load() {
        let merged = buckets(&[sample(30, 1, 10.0), sample(35, 4, 20.0), sample(60, 2, 5.0)], 30);
        let values: Vec<(u64, usize, f32)> = merged.iter().map(|sample| (sample.at, sample.website, sample.cpu)).collect();
        assert_eq!(values, [(30, 4, 15.0), (60, 2, 5.0)]);
    }

    #[test]
    fn all_time_stays_readable() {
        assert_eq!(Range::spread(0), HOUR);
        assert_eq!(Range::spread(ALL_POINTS * HOUR), HOUR);
        assert_eq!(Range::spread(365 * 24 * HOUR), 49 * HOUR);
    }

    #[test]
    fn unknown_ranges_show_one_hour() {
        assert_eq!(Range::named("nope"), Range::named("1h"));
    }

}
