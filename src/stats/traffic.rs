use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use sawe::sqlx::{self, Row, SqlitePool};

use crate::Error;

use super::history::{Range, ALL, HOUR, STORED};



const MINUTE: u64 = 60;
const PENDING_MAX: usize = 5_000;
const OTHER: &str = "other";

type Counts = HashMap<(u64, String), (u64, u64)>;

static PENDING: LazyLock<Mutex<Counts>> = LazyLock::new(Mutex::default);



#[derive(Debug, serde::Serialize)]
pub struct Point {
    pub at: u64,
    pub counts: Vec<(u64, u64)>,
}

#[derive(Debug, serde::Serialize)]
pub struct Traffic {
    pub step: u64,
    pub hosts: Vec<String>,
    pub points: Vec<Point>,
}



pub fn count(host: &str, bot: bool, at: u64) {
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    let key = (at / MINUTE * MINUTE, host.to_string());
    if pending.len() >= PENDING_MAX && !pending.contains_key(&key) {
        return;
    }
    let counts = pending.entry(key).or_default();
    if bot {
        counts.1 += 1;
    } else {
        counts.0 += 1;
    }
}

pub async fn flush(pool: &SqlitePool, hosts: &[String]) -> Result<(), Error> {
    let pending: Counts = std::mem::take(&mut *PENDING.lock().unwrap_or_else(|e| e.into_inner()));

    for ((at, host), (guests, bots)) in pending {
        let host = hosts.iter().find(|known| **known == host).map_or(OTHER, String::as_str);
        for (query, at) in [
            ("INSERT INTO stats_visits (at, host, guests, bots) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (at, host) DO UPDATE SET guests = guests + excluded.guests, bots = bots + excluded.bots", at),
            ("INSERT INTO stats_visit_hours (at, host, guests, bots) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (at, host) DO UPDATE SET guests = guests + excluded.guests, bots = bots + excluded.bots", at / HOUR * HOUR),
        ] {
            sqlx::query(query)
                .bind(at as i64)
                .bind(host)
                .bind(guests as i64)
                .bind(bots as i64)
                .execute(pool)
                .await?;
        }
        sqlx::query("DELETE FROM stats_visits WHERE at < ?1")
            .bind(at.saturating_sub(STORED) as i64)
            .execute(pool)
            .await?;
    }
    Ok(())
}

fn fill(rows: &[(u64, String, u64, u64)], hosts: &[String], first: u64, now: u64, step: u64) -> Vec<Point> {
    let start = first / step * step;
    let mut points: Vec<Point> = (start..=now).step_by(step as usize).map(|at| Point { at, counts: vec![(0, 0); hosts.len()] }).collect();

    for (at, host, guests, bots) in rows {
        let index = (at.saturating_sub(start) / step) as usize;
        let column = hosts.iter().position(|known| known == host);
        if let (Some(point), Some(column)) = (points.get_mut(index), column) {
            point.counts[column].0 += guests;
            point.counts[column].1 += bots;
        }
    }
    points
}

pub async fn read(pool: &SqlitePool, known: &[String], range: Range, now: u64) -> Result<Traffic, Error> {
    flush(pool, known).await?;

    let (table, first, step) = if range.seconds == ALL {
        let first = sqlx::query_scalar::<_, Option<i64>>("SELECT MIN(at) FROM stats_visit_hours").fetch_one(pool).await?;
        let first = first.map_or(now, |first| first as u64);
        ("SELECT at, host, guests, bots FROM stats_visit_hours WHERE at >= ?1", first, Range::spread(now.saturating_sub(first)))
    } else {
        ("SELECT at, host, guests, bots FROM stats_visits WHERE at >= ?1", now.saturating_sub(range.seconds), range.step.max(MINUTE))
    };

    let rows = sqlx::query(table)
        .bind((first / step * step) as i64)
        .fetch_all(pool)
        .await?
        .iter()
        .map(|row| Ok((
            row.try_get::<i64, _>("at")? as u64,
            row.try_get::<String, _>("host")?,
            row.try_get::<i64, _>("guests")? as u64,
            row.try_get::<i64, _>("bots")? as u64,
        )))
        .collect::<Result<Vec<_>, Error>>()?;

    let mut hosts = known.to_vec();
    hosts.push(OTHER.to_string());
    let points = fill(&rows, &hosts, first, now, step);

    Ok(Traffic { step, hosts, points })
}



#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn empty_times_stay_at_zero() {
        let hosts = ["p1mo.dev".to_string(), "other".to_string()];
        let rows = [(60, "p1mo.dev".to_string(), 2, 1), (180, "other".to_string(), 0, 4)];
        let counts: Vec<Vec<(u64, u64)>> = fill(&rows, &hosts, 70, 200, 60).into_iter().map(|point| point.counts).collect();
        assert_eq!(counts, [vec![(2, 1), (0, 0)], vec![(0, 0), (0, 0)], vec![(0, 0), (0, 4)]]);
    }

}
