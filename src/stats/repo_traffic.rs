use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use sawe::sqlx::{self, Row, SqlitePool};
use sawe::tokio;
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::github::api_base;
use crate::helpers::http_client;
use crate::Error;



const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const LOOK_EVERY: Duration = Duration::from_secs(60);
const TIMEOUT: Duration = Duration::from_secs(20);
const REFERRERS: i64 = 10;
const SHARED: &str = "GITHUB_TOKEN";

static ACCESS: Mutex<Vec<Access>> = Mutex::new(Vec::new());



#[derive(Deserialize)]
struct Clones {
    clones: Vec<Point>,
}

#[derive(Deserialize)]
struct Views {
    views: Vec<Point>,
}

#[derive(Deserialize)]
struct Point {
    timestamp: String,
    count: u64,
    uniques: u64,
}

#[derive(Debug, Deserialize, serde::Serialize)]
pub struct Referrer {
    pub referrer: String,
    pub count: u64,
    pub uniques: u64,
}

#[derive(Debug, Default, serde::Serialize)]
pub struct Day {
    pub day: String,
    pub clones: u64,
    pub cloners: u64,
    pub views: u64,
    pub visitors: u64,
}

#[derive(Debug, serde::Serialize)]
pub struct Repo {
    pub repo: String,
    pub days: Vec<Day>,
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Access {
    pub owner: String,
    pub variable: String,
    pub token: bool,
    pub repos: usize,
    pub readable: usize,
    pub problem: String,
}

#[derive(Debug, serde::Serialize)]
pub struct RepoTraffic {
    pub owners: Vec<Access>,
    pub repos: Vec<Repo>,
    pub referrers: Vec<Referrer>,
}



pub fn variable_of(owner: &str) -> String {
    let name: String = owner.chars().map(|letter| if letter.is_ascii_alphanumeric() { letter.to_ascii_uppercase() } else { '_' }).collect();
    format!("{SHARED}_{name}")
}

fn token_of(owner: &str, value: impl Fn(&str) -> Option<String>) -> Option<(String, String)> {
    [variable_of(owner), SHARED.to_string()]
        .into_iter()
        .find_map(|variable| value(&variable).filter(|token| !token.is_empty()).map(|token| (variable, token)))
}

fn environment(variable: &str) -> Option<String> {
    std::env::var(variable).ok()
}

async fn get<T: DeserializeOwned>(http: &reqwest::Client, url: &str, token: &str) -> Result<Option<T>, Error> {
    let response = http.get(url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .bearer_auth(token)
        .send()
        .await?;

    let status = response.status().as_u16();
    let limited = response.headers().get("x-ratelimit-remaining").is_some_and(|remaining| remaining == "0");
    if status == 401 {
        return Err(Error::Other("GitHub rejected the token".to_string()));
    }
    if status == 404 || (status == 403 && !limited) {
        return Ok(None);
    }
    Ok(Some(response.error_for_status()?.json().await?))
}

async fn store_days(pool: &SqlitePool, repo: &str, kind: &str, points: &[Point]) -> Result<(), Error> {
    for point in points {
        sqlx::query("INSERT INTO stats_repo_traffic (repo, kind, day, count, uniques) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (repo, kind, day) DO UPDATE SET count = MAX(count, excluded.count), uniques = MAX(uniques, excluded.uniques)")
            .bind(repo)
            .bind(kind)
            .bind(point.timestamp.chars().take(10).collect::<String>())
            .bind(point.count as i64)
            .bind(point.uniques as i64)
            .execute(pool)
            .await?;
    }
    Ok(())
}

async fn store_referrers(pool: &SqlitePool, repo: &str, referrers: &[Referrer]) -> Result<(), Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM stats_referrers WHERE repo = ?1").bind(repo).execute(&mut *tx).await?;
    for referrer in referrers {
        sqlx::query("INSERT INTO stats_referrers (repo, referrer, count, uniques) VALUES (?1, ?2, ?3, ?4)")
            .bind(repo)
            .bind(&referrer.referrer)
            .bind(referrer.count as i64)
            .bind(referrer.uniques as i64)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn sync_repo(pool: &SqlitePool, http: &reqwest::Client, repo: &str, token: &str) -> Result<bool, Error> {
    let base = format!("{}/repos/{repo}/traffic", api_base());

    let Some(clones) = get::<Clones>(http, &format!("{base}/clones"), token).await? else {
        return Ok(false);
    };
    store_days(pool, repo, "clones", &clones.clones).await?;

    if let Some(views) = get::<Views>(http, &format!("{base}/views"), token).await? {
        store_days(pool, repo, "views", &views.views).await?;
    }
    if let Some(referrers) = get::<Vec<Referrer>>(http, &format!("{base}/popular/referrers"), token).await? {
        store_referrers(pool, repo, &referrers).await?;
    }
    Ok(true)
}

async fn repos_by_owner(pool: &SqlitePool) -> Result<BTreeMap<String, Vec<String>>, Error> {
    let mut owners: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for row in sqlx::query("SELECT owner, repo FROM gh_repos WHERE (listed = 1 OR tracked = 1) AND is_fork = 0 ORDER BY owner, repo").fetch_all(pool).await? {
        let owner: String = row.try_get("owner")?;
        let repo = format!("{owner}/{}", row.try_get::<String, _>("repo")?);
        owners.entry(owner).or_default().push(repo);
    }
    Ok(owners)
}

async fn sync_owner(pool: &SqlitePool, http: &reqwest::Client, owner: &str, repos: &[String]) -> Access {
    let mut access = Access { owner: owner.to_string(), variable: variable_of(owner), repos: repos.len(), ..Access::default() };
    let Some((variable, token)) = token_of(owner, environment) else {
        access.problem = "no token".to_string();
        return access;
    };
    access.variable = variable;
    access.token = true;

    for repo in repos {
        match sync_repo(pool, http, repo, &token).await {
            Ok(true) => access.readable += 1,
            Ok(false) => access.problem = "the token may not read traffic here".to_string(),
            Err(e) => {
                tracing::warn!("stats: traffic of {repo} not updated: {e}");
                access.problem = e.to_string();
                break;
            },
        }
    }
    access
}

async fn sync_all(pool: &SqlitePool, owners: &BTreeMap<String, Vec<String>>) -> Result<(), Error> {
    let http = http_client(TIMEOUT)?;
    for (owner, repos) in owners {
        let access = sync_owner(pool, &http, owner, repos).await;
        if !access.problem.is_empty() {
            tracing::warn!("stats: traffic of {} of {} repositories of {owner} read with {}: {}", access.readable, access.repos, access.variable, access.problem);
        }
        let mut known = ACCESS.lock().unwrap_or_else(|e| e.into_inner());
        known.retain(|other| other.owner != access.owner);
        known.push(access);
    }
    ACCESS.lock().unwrap_or_else(|e| e.into_inner()).retain(|access| owners.contains_key(&access.owner));
    Ok(())
}

pub fn sync(pool: SqlitePool) {
    tokio::spawn(async move {
        let mut last: Option<(Instant, BTreeMap<String, Vec<String>>)> = None;
        loop {
            match repos_by_owner(&pool).await {
                Ok(owners) => {
                    let due = last.as_ref().is_none_or(|(at, known)| at.elapsed() >= EVERY || *known != owners);
                    if due && !owners.is_empty() {
                        match sync_all(&pool, &owners).await {
                            Ok(()) => last = Some((Instant::now(), owners)),
                            Err(e) => tracing::warn!("stats: repository traffic not updated: {e}"),
                        }
                    }
                },
                Err(e) => tracing::warn!("stats: repositories not read: {e}"),
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
    });
}

pub async fn read(pool: &SqlitePool) -> Result<RepoTraffic, Error> {
    let mut repos: BTreeMap<String, BTreeMap<String, Day>> = BTreeMap::new();
    for row in sqlx::query("SELECT repo, kind, day, count, uniques FROM stats_repo_traffic").fetch_all(pool).await? {
        let day: String = row.try_get("day")?;
        let count = row.try_get::<i64, _>("count")? as u64;
        let uniques = row.try_get::<i64, _>("uniques")? as u64;

        let found = repos.entry(row.try_get("repo")?).or_default().entry(day.clone()).or_insert_with(|| Day { day, ..Day::default() });
        if row.try_get::<String, _>("kind")? == "clones" {
            (found.clones, found.cloners) = (count, uniques);
        } else {
            (found.views, found.visitors) = (count, uniques);
        }
    }

    let referrers = sqlx::query("SELECT referrer, SUM(count) AS count, SUM(uniques) AS uniques FROM stats_referrers GROUP BY referrer ORDER BY count DESC LIMIT ?1")
        .bind(REFERRERS)
        .fetch_all(pool)
        .await?
        .iter()
        .map(|row| Ok(Referrer {
            referrer: row.try_get("referrer")?,
            count: row.try_get::<i64, _>("count")? as u64,
            uniques: row.try_get::<i64, _>("uniques")? as u64,
        }))
        .collect::<Result<Vec<_>, Error>>()?;

    let mut owners = ACCESS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    owners.sort_by(|a, b| a.owner.cmp(&b.owner));

    Ok(RepoTraffic {
        owners,
        repos: repos.into_iter().map(|(repo, days)| Repo { repo, days: days.into_values().collect() }).collect(),
        referrers,
    })
}



#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn every_owner_can_have_a_token() {
        let value = |variable: &str| match variable {
            "GITHUB_TOKEN_BLOCKZ_CODE" => Some("own".to_string()),
            "GITHUB_TOKEN_P1MO" => Some(String::new()),
            "GITHUB_TOKEN" => Some("shared".to_string()),
            _ => None,
        };
        assert_eq!(token_of("blockz-code", value), Some(("GITHUB_TOKEN_BLOCKZ_CODE".to_string(), "own".to_string())));
        assert_eq!(token_of("p1mo", value), Some(("GITHUB_TOKEN".to_string(), "shared".to_string())));
        assert_eq!(token_of("vemox", |_| None), None);
    }

    #[test]
    fn reads_the_traffic_of_github() {
        let clones: Clones = serde_json::from_str(r#"{"count":17,"uniques":3,"clones":[{"timestamp":"2026-12-20T00:00:00Z","count":2,"uniques":1}]}"#).unwrap();
        assert_eq!((clones.clones[0].count, clones.clones[0].uniques), (2, 1));

        let views: Views = serde_json::from_str(r#"{"count":0,"uniques":0,"views":[]}"#).unwrap();
        assert!(views.views.is_empty());

        let referrers: Vec<Referrer> = serde_json::from_str(r#"[{"referrer":"Google","count":4,"uniques":3}]"#).unwrap();
        assert_eq!(referrers[0].referrer, "Google");
    }

}
