use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sawe::sqlx::{self, Row, SqlitePool};
use sawe::tokio;

use crate::Error;
use crate::usage::Monitor;



const EVERY: Duration = Duration::from_secs(5);
const PER_MINUTE: usize = 12;
const RECENT: usize = 60 * PER_MINUTE;
const STORED: u64 = 30 * 24 * 60 * 60;
const HOUR: u64 = 60 * 60;
const ALL: u64 = u64::MAX;
const ALL_POINTS: u64 = 180;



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

    fn spread(span: u64) -> u64 {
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
}

impl History {

    pub fn new(pool: SqlitePool) -> Self {
        Self { recent: Arc::default(), pool }
    }

    pub fn run(&self, monitor: Monitor) {
        let history = self.clone();
        tokio::spawn(async move {
            history.restore().await;
            tokio::time::sleep(Duration::from_secs(2)).await;
            let mut minute = Vec::with_capacity(PER_MINUTE);
            loop {
                let sample = Sample::take(&monitor);
                history.push(sample);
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
        sqlx::query("DELETE FROM stats_samples WHERE at < ?1")
            .bind(sample.at.saturating_sub(STORED) as i64)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn stored(&self, range: Range, since: u64) -> Result<Vec<Sample>, Error> {
        let rows = sqlx::query("SELECT at / ?1 * ?1 AS bucket, MAX(website) AS website, MAX(park) AS park, MAX(bots) AS bots, AVG(cpu) AS cpu, AVG(ram) AS ram FROM stats_samples WHERE at >= ?2 GROUP BY bucket ORDER BY bucket")
            .bind(range.step as i64)
            .bind(since as i64)
            .fetch_all(&self.pool)
            .await?;

        Self::samples(&rows)
    }

    async fn all_time(&self, now: u64) -> Result<Vec<Sample>, Error> {
        let first = sqlx::query_scalar::<_, Option<i64>>("SELECT MIN(at) FROM stats_hours").fetch_one(&self.pool).await?;
        let step = Range::spread(first.map_or(0, |first| now.saturating_sub(first as u64)));
        let rows = sqlx::query("SELECT at / ?1 * ?1 AS bucket, MAX(website) AS website, MAX(park) AS park, MAX(bots) AS bots, SUM(cpu * samples) / SUM(samples) AS cpu, SUM(ram * samples) / SUM(samples) AS ram FROM stats_hours GROUP BY bucket ORDER BY bucket")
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
        })).collect()
    }

    pub async fn until_now(&self, monitor: &Monitor, range: Range) -> Result<Vec<Sample>, Error> {
        let now = Sample::take(monitor);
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
        Sample { at, website, park: 0, bots: 0, cpu, ram: 0.0 }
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
