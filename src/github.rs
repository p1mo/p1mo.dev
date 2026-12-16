use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sawe::sqlx::{self, Row, SqliteConnection};
use sawe::tokio::time::{interval, sleep};
use tracing::{debug, info, warn, error};

use crate::Error;
use crate::helpers::http_client;
use crate::helpers::references::on_stats_view;
use crate::routes::references::Stats;

const GITHUB_API: &str = "https://api.github.com";
const USER_AGENT: &str = "github-fetcher/1.0"; // GitHub requires a User-Agent

type Languages = BTreeMap<String, i64>;

#[derive(Debug, Clone, serde::Deserialize)]
struct Repository {
    id: u32,
    name: String,
    forks_count: u32,
    stargazers_count: u32,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct CommitsSearch {
    total_count: u32,
}

/// Tracks the current rate-limit window from response headers.
struct RateLimit {
    remaining: u32,
    reset_at: SystemTime,
}

impl RateLimit {
    fn from_headers(headers: &reqwest::header::HeaderMap) -> Option<Self> {
        let remaining = headers.get("x-ratelimit-remaining")?.to_str().ok()?.parse().ok()?;
        let reset_unix: u64 = headers.get("x-ratelimit-reset")?.to_str().ok()?.parse().ok()?;
        Some(Self {
            remaining,
            reset_at: UNIX_EPOCH + Duration::from_secs(reset_unix),
        })
    }

    async fn wait_if_needed(&self) {
        if self.remaining == 0 {
            if let Ok(dur) = self.reset_at.duration_since(SystemTime::now()) {
                let sleep_for = dur + Duration::from_secs(2); // small buffer
                warn!(
                    remaining = self.remaining,
                    sleep_secs = sleep_for.as_secs(),
                    "rate limit exhausted, sleeping until reset"
                );
                sleep(sleep_for).await;
            }
        }
    }
}

/// Performs a GET, updates rate-limit state, and handles 403/429 with backoff.
async fn github_get(
    http: &reqwest::Client,
    url: &str,
    token: Option<&str>,
    etag: Option<&str>,
) -> Result<reqwest::Response, Error> {
    let mut req = http
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28");

    if let Some(tok) = token {
        req = req.bearer_auth(tok);
    }
    if let Some(etag) = etag {
        req = req.header("If-None-Match", etag);
    }

    let mut attempt = 0;
    loop {
        attempt += 1;
        let resp = req.try_clone().unwrap().send().await.map_err(|e| Error::from(e))?;

        if let Some(rl) = RateLimit::from_headers(resp.headers()) {
            rl.wait_if_needed().await;
        }

        match resp.status().as_u16() {
            200 | 304 => return Ok(resp),
            403 | 429 => {
                let retry_after = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                    .map(Duration::from_secs)
                    .unwrap_or(Duration::from_secs(60));

                if attempt >= 5 {
                    return Err(Error::Other(format!(
                        "GitHub rate-limited after {attempt} attempts: {}",
                        resp.status()
                    )));
                }
                warn!(status = %resp.status(), retry_secs = retry_after.as_secs(), "backing off");
                sleep(retry_after).await;
            }
            status => {
                let body = resp.text().await.unwrap_or_default();
                return Err(Error::Other(format!("GitHub API error {status}: {body}")));
            }
        }
    }
}

pub async fn run_sync(pool: &sqlx::SqlitePool, owners: Vec<String>) -> Result<(), Error> {
    let token = std::env::var("GITHUB_TOKEN").ok();
    if token.is_none() {
        warn!("No GITHUB_TOKEN set — running unauthenticated (60 req/hour). \
               Consider adding a token for 5000/hour and free 304s.");
    }

    let mut timer = interval(Duration::from_secs(60 * 60));
    // first tick is immediate
    loop {
        if let Err(e) = do_sync(pool, &owners, token.as_deref()).await {
            error!(error = %e, "github sync failed");
        }
        if let Err(e) = get_github_stats(pool).await {
            error!(error = %e, "failed to refresh stats view");
        }
        timer.tick().await;
    }
}

async fn do_sync(
    pool: &sqlx::SqlitePool,
    owners: &[String],
    token: Option<&str>,
) -> Result<(), Error> {
    let http = http_client(Duration::from_secs(15))?; // slightly higher timeout
    let mut conn = pool.acquire().await?;

    for owner in owners {
        info!(owner, "syncing owner");

        // 1. List repositories (with pagination)
        let repos = fetch_all_repos(&http, owner, token).await?;

        // 2. Total commits via search (separate rate-limit bucket)
        let commits = fetch_commit_count(&http, owner, token).await?;
        sqlx::query(
            r#"INSERT INTO github_commits (owner, commits)
               VALUES (?1, ?2)
               ON CONFLICT(owner) DO UPDATE SET commits = excluded.commits"#,
        )
        .bind(owner)
        .bind(commits)
        .execute(&mut *conn)
        .await?;

        // 3. Upsert repos + languages only when something changed
        for repo in repos {
            upsert_repo(&mut conn, owner, &repo).await?;

            // Only hit /languages if stars or forks changed (or first time)
            let changed = sqlx::query_scalar::<_, i64>(
                r#"SELECT COUNT(*) FROM github_repos
                   WHERE repo_id = ?1
                     AND (stars != ?2 OR forks != ?3)"#,
            )
            .bind(repo.id)
            .bind(repo.stargazers_count)
            .bind(repo.forks_count)
            .fetch_one(&mut *conn)
            .await?
                > 0;

            // Always fetch on first insert (rows_affected from upsert would be cleaner,
            // but the above works with the current schema).
            if changed || !language_exists(&mut conn, repo.id).await? {
                fetch_and_store_languages(&http, &mut conn, owner, &repo, token).await?;
            } else {
                debug!(repo = %repo.name, "skipping languages (unchanged)");
            }
        }
    }

    Ok(())
}

async fn fetch_all_repos(
    http: &reqwest::Client,
    owner: &str,
    token: Option<&str>,
) -> Result<Vec<Repository>, Error> {
    let mut all = Vec::new();
    let mut page = 1u32;

    loop {
        let url = format!(
            "{GITHUB_API}/users/{owner}/repos?type=owner&per_page=100&page={page}"
        );
        let resp = github_get(http, &url, token, None).await?;

        if resp.status() == 304 {
            // Unauthenticated 304 still costs a request, but we can still short-circuit
            break;
        }

        let batch: Vec<Repository> = resp.json().await.map_err(Error::from)?;
        if batch.is_empty() {
            break;
        }
        all.extend(batch);
        if all.len() < page as usize * 100 {
            break; // last page
        }
        page += 1;
    }

    Ok(all)
}

async fn fetch_commit_count(
    http: &reqwest::Client,
    owner: &str,
    token: Option<&str>,
) -> Result<u32, Error> {
    let url = format!("{GITHUB_API}/search/commits?q=author:{owner}&per_page=1");
    let resp = github_get(http, &url, token, None).await?;
    let data: CommitsSearch = resp.json().await.map_err(Error::from)?;
    Ok(data.total_count)
}

async fn upsert_repo(
    conn: &mut SqliteConnection,
    owner: &str,
    repo: &Repository,
) -> Result<(), Error> {
    sqlx::query(
        r#"
        INSERT INTO github_repos (repo_id, owner, repo, stars, forks)
        VALUES (?1, ?2, ?3, ?4, ?5)
        ON CONFLICT(repo_id) DO UPDATE SET
            owner = excluded.owner,
            repo  = excluded.repo,
            stars = excluded.stars,
            forks = excluded.forks
        "#,
    )
    .bind(repo.id)
    .bind(owner)
    .bind(&repo.name)
    .bind(repo.stargazers_count)
    .bind(repo.forks_count)
    .execute(conn)
    .await?;
    Ok(())
}

async fn language_exists(conn: &mut SqliteConnection, repo_id: u32) -> Result<bool, Error> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM github_languages WHERE repo_id = ?1",
    )
    .bind(repo_id)
    .fetch_one(conn)
    .await?;
    Ok(count > 0)
}

async fn fetch_and_store_languages(
    http: &reqwest::Client,
    conn: &mut SqliteConnection,
    owner: &str,
    repo: &Repository,
    token: Option<&str>,
) -> Result<(), Error> {
    let url = format!("{GITHUB_API}/repos/{owner}/{}/languages", repo.name);
    let resp = github_get(http, &url, token, None).await?;

    if resp.status() == 304 {
        return Ok(());
    }

    let langs: BTreeMap<String, u64> = resp.json().await.map_err(Error::from)?;

    for (name, bytes) in langs {
        let bytes = i64::try_from(bytes).unwrap_or(i64::MAX);
        sqlx::query(
            r#"
            INSERT INTO github_languages (repo_id, title, bytes)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(repo_id, title) DO UPDATE SET
                bytes = excluded.bytes
            "#,
        )
        .bind(repo.id)
        .bind(&name)
        .bind(bytes)
        .execute(&mut *conn)
        .await?;
    }

    Ok(())
}

// get_github_stats stays almost the same — just better error handling if you want
pub async fn get_github_stats(pool: &sqlx::SqlitePool) -> Result<(), sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT
            COUNT(*) AS total_repos,
            COALESCE(SUM(stars), 0) AS total_stars,
            COALESCE(SUM(forks), 0) AS total_forks,
            (SELECT COALESCE(SUM(commits), 0) FROM github_commits) AS total_commits
        FROM github_repos
        "#,
    )
    .fetch_one(pool)
    .await?;

    let total_repos: i64 = row.try_get("total_repos")?;
    let total_stars: i64 = row.try_get("total_stars")?;
    let total_forks: i64 = row.try_get("total_forks")?;
    let total_commits: i64 = row.try_get("total_commits")?;

    let rows = sqlx::query(
        r#"
        SELECT title AS language, SUM(bytes) AS total_bytes
        FROM github_languages
        GROUP BY title
        ORDER BY total_bytes DESC
        "#,
    )
    .fetch_all(pool)
    .await?;

    let mut languages = Languages::new();
    for row in rows {
        languages.insert(row.try_get("language")?, row.try_get("total_bytes")?);
    }

    let last_synced_at = time::OffsetDateTime::now_utc();

    on_stats_view(move |stats| {
        stats.stats = Stats {
            total_repos,
            total_stars,
            total_forks,
            total_commits,
            languages: languages.clone(),
            last_synced_at: last_synced_at.to_string(),
            extra: None,
        };
    });

    Ok(())
}