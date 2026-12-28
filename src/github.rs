//! GitHub -> SQLite -> github page.
//!
//! * `run_sync` reads the owners of `config.json` and every repository named in `database/github.json`
//!   from the GitHub API and keeps them in the `gh_*` tables (see `_migrations/01_create.sql`).
//! * After every round the page data is rebuilt from SQL into one in-memory snapshot. The stats hook (registered
//!   once) and [`apply_live`] read that snapshot on every request, so the page always shows the newest round.
//! * Nothing is trusted from an older round: repos that are gone on GitHub are removed, a failed request keeps
//!   the old value of exactly that part, and `last_synced_at` only moves when the whole round worked.

use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sawe::sqlx::{self, Row, SqlitePool};
use sawe::tokio::time::sleep;
use tracing::{debug, error, info, warn};

use crate::helpers::github::{on_stats_view, rfc3339_utc};
use crate::helpers::http_client;
use crate::routes::github::{GithubPage, StarredRepo};
use crate::stats::variable_of;
use crate::{Error, JsonDB};

const GITHUB_API: &str = "https://api.github.com";

/// `GITHUB_API_URL` replaces the API address (GitHub Enterprise, tests).
pub(crate) fn api_base() -> String {
    std::env::var("GITHUB_API_URL").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| GITHUB_API.to_string()).trim_end_matches('/').to_string()
}
const USER_AGENT: &str = "p1mo-github-sync/1.0"; // GitHub requires a User-Agent
const ROUND_EVERY: Duration = Duration::from_secs(60 * 60);
/// A round with a failed request is tried again sooner.
const RETRY_AFTER_FAILURE: Duration = Duration::from_secs(10 * 60);
/// Longest we wait for a rate-limit window to reset before giving up on the request.
const MAX_RATE_WAIT: Duration = Duration::from_secs(15 * 60);
/// How many of the own repositories with stars the page lists, the ones with the most stars first.
const STARRED_ON_PAGE: i64 = 60;



// ------------------------------------------------------------------------------------------------------------
// live snapshot (what the page reads)
// ------------------------------------------------------------------------------------------------------------

/// One repository as the page needs it.
#[derive(Debug, Clone)]
pub struct RepoLive {
    pub owner: String,
    pub repo: String,
    pub description: Option<String>,
    pub language: Option<String>,
    pub stars: i64,
    pub forks: i64,
    pub pushed_at: Option<String>,
    pub last_commit_at: Option<String>,
}

/// The numbers on top of the github page plus every stored repository.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub total_repos: i64,
    pub total_stars: i64,
    pub total_forks: i64,
    pub total_commits: i64,
    pub languages: BTreeMap<String, i64>,
    /// RFC 3339, empty until a round worked completely.
    pub synced_at: String,
    pub repos: Vec<RepoLive>,
    /// Own repositories that have stars, most stars first, at most [`STARRED_ON_PAGE`].
    pub starred: Vec<StarredRepo>,
    /// All of them, also those the page does not list.
    pub starred_total: i64,
}

static LIVE: RwLock<Option<Arc<Snapshot>>> = RwLock::new(None);

/// The newest snapshot, `None` while the database has nothing yet (the values of `github.json` show then).
pub fn live() -> Option<Arc<Snapshot>> {
    LIVE.read().unwrap_or_else(|e| e.into_inner()).clone()
}

fn publish(snapshot: Snapshot) {
    *LIVE.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(snapshot));
}

/// Writes the live data of GitHub into the repositories of `github.json`: stars, forks, description, language,
/// last commit and last push. `development`, `featured` and everything else you wrote there stays as it is, and a
/// value GitHub has not got (no description, no language) keeps what the file says.
pub fn apply_live(page: &mut GithubPage) {
    let Some(snapshot) = live() else { return };
    page.starred = snapshot.starred.clone();
    page.starred_total = snapshot.starred_total;
    for repo in &mut page.repositories {
        let Some(live) = snapshot.repos.iter().find(|r| r.owner.eq_ignore_ascii_case(&repo.owner) && r.repo.eq_ignore_ascii_case(&repo.repo)) else {
            continue;
        };
        repo.stars = Some(live.stars.max(0) as u64);
        repo.forks = Some(live.forks.max(0) as u64);
        if live.description.is_some() {
            repo.description = live.description.clone();
        }
        if live.language.is_some() {
            repo.language = live.language.clone();
        }
        if let Some(commit) = live.last_commit_at.as_ref().or(live.pushed_at.as_ref()) {
            repo.last_commit = Some(commit.clone());
        }
        if let Some(pushed) = &live.pushed_at {
            repo.updated_at = Some(pushed.chars().take(7).collect()); // 2026-12
        }
    }
}

async fn load_snapshot(pool: &SqlitePool, owners: &[String]) -> Result<Snapshot, Error> {
    // what counts for the totals (here and in the language query): own work, no forks, of the configured owners
    // and the repositories named in github.json
    let totals = sqlx::query(
        "SELECT COUNT(*) AS repos, COALESCE(SUM(stars), 0) AS stars, COALESCE(SUM(forks), 0) AS forks FROM gh_repos WHERE (listed = 1 OR tracked = 1) AND is_fork = 0",
    )
    .fetch_one(pool)
    .await?;

    let mut total_commits = 0i64;
    for row in sqlx::query("SELECT owner, commits FROM gh_owners").fetch_all(pool).await? {
        let owner: String = row.try_get("owner")?;
        if owners.iter().any(|o| o.eq_ignore_ascii_case(&owner)) {
            total_commits += row.try_get::<i64, _>("commits")?;
        }
    }

    let mut languages = BTreeMap::new();
    let rows = sqlx::query(
        "SELECT l.title AS title, SUM(l.bytes) AS bytes FROM gh_languages l JOIN gh_repos r ON r.repo_id = l.repo_id WHERE (r.listed = 1 OR r.tracked = 1) AND r.is_fork = 0 GROUP BY l.title HAVING SUM(l.bytes) > 0",
    )
    .fetch_all(pool)
    .await?;
    for row in rows {
        languages.insert(row.try_get::<String, _>("title")?, row.try_get::<i64, _>("bytes")?);
    }

    let mut repos = Vec::new();
    for row in sqlx::query("SELECT owner, repo, description, language, stars, forks, pushed_at, last_commit_at FROM gh_repos ORDER BY owner, repo").fetch_all(pool).await? {
        repos.push(RepoLive {
            owner: row.try_get("owner")?,
            repo: row.try_get("repo")?,
            description: row.try_get::<Option<String>, _>("description")?.filter(|d| !d.trim().is_empty()),
            language: row.try_get("language")?,
            stars: row.try_get("stars")?,
            forks: row.try_get("forks")?,
            pushed_at: row.try_get("pushed_at")?,
            last_commit_at: row.try_get("last_commit_at")?,
        });
    }

    // the same repositories the totals count: own work, no forks
    let starred_total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM gh_repos WHERE (listed = 1 OR tracked = 1) AND is_fork = 0 AND stars > 0").fetch_one(pool).await?;
    let mut starred = Vec::new();
    let rows = sqlx::query(
        "SELECT owner, repo, description, language, stars, archived FROM gh_repos WHERE (listed = 1 OR tracked = 1) AND is_fork = 0 AND stars > 0 ORDER BY stars DESC, forks DESC, repo LIMIT ?1",
    )
    .bind(STARRED_ON_PAGE)
    .fetch_all(pool)
    .await?;
    for row in rows {
        starred.push(StarredRepo {
            owner: row.try_get("owner")?,
            repo: row.try_get("repo")?,
            description: row.try_get::<Option<String>, _>("description")?.filter(|d| !d.trim().is_empty()),
            language: row.try_get("language")?,
            stars: row.try_get("stars")?,
            archived: row.try_get("archived")?,
        });
    }

    let synced_at = sqlx::query_scalar::<_, String>("SELECT value FROM gh_state WHERE key = 'synced_at'").fetch_optional(pool).await?.unwrap_or_default();

    Ok(Snapshot {
        total_repos: totals.try_get("repos")?,
        total_stars: totals.try_get("stars")?,
        total_forks: totals.try_get("forks")?,
        total_commits,
        languages,
        synced_at,
        repos,
        starred,
        starred_total,
    })
}

async fn refresh_snapshot(pool: &SqlitePool, owners: &[String]) {
    match load_snapshot(pool, owners).await {
        Ok(snapshot) if snapshot.repos.is_empty() && snapshot.synced_at.is_empty() => debug!("github cache is empty, page keeps the values of github.json"),
        Ok(snapshot) => publish(snapshot),
        Err(e) => error!(error = %e, "could not rebuild the github snapshot"),
    }
}



// ------------------------------------------------------------------------------------------------------------
// GitHub API
// ------------------------------------------------------------------------------------------------------------

#[derive(Debug, serde::Deserialize)]
struct ApiOwner {
    login: String,
}

#[derive(Debug, serde::Deserialize)]
struct ApiRepo {
    id: i64,
    name: String,
    owner: ApiOwner,
    description: Option<String>,
    language: Option<String>,
    #[serde(default)]
    stargazers_count: i64,
    #[serde(default)]
    forks_count: i64,
    #[serde(default)]
    archived: bool,
    #[serde(default)]
    fork: bool,
    pushed_at: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct CommitsSearch {
    total_count: i64,
}

#[derive(Debug, serde::Deserialize)]
struct ApiCommit {
    commit: ApiCommitInner,
}

#[derive(Debug, serde::Deserialize)]
struct ApiCommitInner {
    committer: Option<ApiStamp>,
    author: Option<ApiStamp>,
}

#[derive(Debug, serde::Deserialize)]
struct ApiStamp {
    date: Option<String>,
}

/// What a request came back with. A missing repository is an answer, not a failure.
enum Reply {
    Found(reqwest::Response),
    NotFound,
    /// 409: the repository has no commits.
    Empty,
}

fn header_u64(headers: &reqwest::header::HeaderMap, name: &str) -> Option<u64> {
    headers.get(name)?.to_str().ok()?.parse().ok()
}

/// How long until the rate-limit window of this response resets.
fn until_reset(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let reset = UNIX_EPOCH + Duration::from_secs(header_u64(headers, "x-ratelimit-reset")?);
    reset.duration_since(SystemTime::now()).ok()
}

/// The tokens to try for an owner: `GITHUB_TOKEN_<OWNER>`, then `GITHUB_TOKEN`, the same variables the traffic
/// statistics read. Empty when neither is set.
fn tokens_of(owner: &str, value: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let mut tokens: Vec<String> = [variable_of(owner), "GITHUB_TOKEN".to_string()]
        .iter()
        .filter_map(|variable| value(variable))
        .map(|token| token.trim().to_string())
        .filter(|token| !token.is_empty())
        .collect();
    tokens.dedup();
    tokens
}

fn environment(variable: &str) -> Option<String> {
    std::env::var(variable).ok()
}

/// GET with the headers GitHub wants. Rate limits (`429`, or `403` with an empty window) are waited out, any other
/// `403` is a real refusal and fails at once instead of waiting five minutes five times. A token that is rejected
/// (`401`) or refused (`403`) is dropped for this request and the next one is tried, at last no token at all
/// (everything read here is public).
async fn github_get(http: &reqwest::Client, url: &str, tokens: &[String]) -> Result<Reply, Error> {
    let mut tokens = tokens.iter();
    let mut token = tokens.next();
    let mut attempt = 0;
    loop {
        attempt += 1;
        let mut req = http
            .get(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(token) = token {
            req = req.bearer_auth(token);
        }
        let resp = req.send().await?;
        let status = resp.status().as_u16();

        match status {
            200 => {
                // the window is used up: wait for it now, the next request would only be refused
                if header_u64(resp.headers(), "x-ratelimit-remaining") == Some(0) {
                    if let Some(wait) = until_reset(resp.headers()) {
                        if wait <= MAX_RATE_WAIT {
                            warn!(wait_secs = wait.as_secs(), "rate limit used up, waiting for the reset");
                            sleep(wait + Duration::from_secs(2)).await;
                        }
                    }
                }
                return Ok(Reply::Found(resp));
            }
            401 if token.is_some() => {
                warn!(url, "GitHub rejected a token (expired or revoked?), trying without it");
                token = tokens.next();
                attempt = 0;
            }
            404 => return Ok(Reply::NotFound),
            409 => return Ok(Reply::Empty),
            403 | 429 => {
                let limited = status == 429
                    || header_u64(resp.headers(), "x-ratelimit-remaining") == Some(0)
                    || resp.headers().contains_key("retry-after");
                if !limited && token.is_some() {
                    warn!(url, "a token may not read this, trying without it");
                    token = tokens.next();
                    attempt = 0;
                    continue;
                }
                if !limited {
                    let body = resp.text().await.unwrap_or_default();
                    return Err(Error::Other(format!("GitHub refused {url}: {status} {body}")));
                }
                let wait = header_u64(resp.headers(), "retry-after")
                    .map(Duration::from_secs)
                    .or_else(|| until_reset(resp.headers()))
                    .unwrap_or(Duration::from_secs(60))
                    + Duration::from_secs(2);
                if attempt >= 3 || wait > MAX_RATE_WAIT {
                    return Err(Error::Other(format!("GitHub rate limit on {url}, reset in {} s", wait.as_secs())));
                }
                warn!(status, wait_secs = wait.as_secs(), "rate limited, waiting");
                sleep(wait).await;
            }
            _ => {
                let body = resp.text().await.unwrap_or_default();
                return Err(Error::Other(format!("GitHub API error {status} for {url}: {body}")));
            }
        }
    }
}

/// `/users/{owner}/repos`, every page. `None` when the owner does not exist (any more).
async fn fetch_owner_repos(http: &reqwest::Client, owner: &str, tokens: &[String]) -> Result<Option<Vec<ApiRepo>>, Error> {
    let api = api_base();
    let mut all = Vec::new();
    for page in 1u32.. {
        let url = format!("{api}/users/{owner}/repos?type=owner&per_page=100&page={page}");
        let Reply::Found(resp) = github_get(http, &url, tokens).await? else { return Ok(None) };
        let batch: Vec<ApiRepo> = resp.json().await?;
        let last = batch.len() < 100;
        all.extend(batch);
        if last {
            break;
        }
    }
    Ok(Some(all))
}

async fn fetch_repo(http: &reqwest::Client, owner: &str, repo: &str, tokens: &[String]) -> Result<Option<ApiRepo>, Error> {
    let api = api_base();
    match github_get(http, &format!("{api}/repos/{owner}/{repo}"), tokens).await? {
        Reply::Found(resp) => Ok(Some(resp.json().await?)),
        _ => Ok(None),
    }
}

/// Bytes per language of a repository. `None` when the repository is gone.
async fn fetch_languages(http: &reqwest::Client, owner: &str, repo: &str, tokens: &[String]) -> Result<Option<BTreeMap<String, i64>>, Error> {
    let api = api_base();
    match github_get(http, &format!("{api}/repos/{owner}/{repo}/languages"), tokens).await? {
        Reply::Found(resp) => Ok(Some(resp.json().await?)),
        Reply::NotFound => Ok(None),
        Reply::Empty => Ok(Some(BTreeMap::new())),
    }
}

/// Date of the newest commit on the default branch. `Ok(None)` for an empty repository.
async fn fetch_last_commit(http: &reqwest::Client, owner: &str, repo: &str, tokens: &[String]) -> Result<Option<String>, Error> {
    let api = api_base();
    match github_get(http, &format!("{api}/repos/{owner}/{repo}/commits?per_page=1"), tokens).await? {
        Reply::Found(resp) => {
            let commits: Vec<ApiCommit> = resp.json().await?;
            Ok(commits.into_iter().next().and_then(|c| c.commit.committer.and_then(|s| s.date).or(c.commit.author.and_then(|s| s.date))))
        }
        _ => Ok(None),
    }
}

/// Commits of the owner in all public repositories (commit search, its own rate-limit bucket).
async fn fetch_commit_count(http: &reqwest::Client, owner: &str, tokens: &[String]) -> Result<i64, Error> {
    let api = api_base();
    let url = format!("{api}/search/commits?q=author:{owner}&per_page=1");
    match github_get(http, &url, tokens).await? {
        Reply::Found(resp) => Ok(resp.json::<CommitsSearch>().await?.total_count),
        _ => Err(Error::Other(format!("commit search for {owner} found nothing"))),
    }
}



// ------------------------------------------------------------------------------------------------------------
// SQL
// ------------------------------------------------------------------------------------------------------------

fn now_rfc3339() -> String {
    rfc3339_utc(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs()))
}

/// Deletes the repositories by id (their languages with them).
async fn delete_repos(pool: &SqlitePool, ids: &[i64]) -> Result<(), Error> {
    for id in ids {
        sqlx::query("DELETE FROM gh_languages WHERE repo_id = ?1").bind(id).execute(pool).await?;
        sqlx::query("DELETE FROM gh_repos WHERE repo_id = ?1").bind(id).execute(pool).await?;
    }
    Ok(())
}

/// Stores what the repository list or `/repos/{owner}/{repo}` returned. Details (languages, last commit) stay as
/// they are, they are read again when `pushed_at` moves on.
async fn upsert_repo(pool: &SqlitePool, repo: &ApiRepo, listed: bool, now: &str) -> Result<(), Error> {
    // a repository that was deleted and created again under the same name has a new id: the old row has to go first
    let stale: Vec<i64> = sqlx::query_scalar("SELECT repo_id FROM gh_repos WHERE owner = ?1 AND repo = ?2 AND repo_id != ?3")
        .bind(&repo.owner.login)
        .bind(&repo.name)
        .bind(repo.id)
        .fetch_all(pool)
        .await?;
    delete_repos(pool, &stale).await?;

    sqlx::query(
        r#"
        INSERT INTO gh_repos (repo_id, owner, repo, description, language, stars, forks, archived, is_fork, pushed_at, listed, synced_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
        ON CONFLICT(repo_id) DO UPDATE SET
            owner       = excluded.owner,
            repo        = excluded.repo,
            description = excluded.description,
            language    = excluded.language,
            stars       = excluded.stars,
            forks       = excluded.forks,
            archived    = excluded.archived,
            is_fork     = excluded.is_fork,
            pushed_at   = excluded.pushed_at,
            listed      = MAX(gh_repos.listed, excluded.listed),
            synced_at   = excluded.synced_at
        "#,
    )
    .bind(repo.id)
    .bind(&repo.owner.login)
    .bind(&repo.name)
    .bind(&repo.description)
    .bind(&repo.language)
    .bind(repo.stargazers_count)
    .bind(repo.forks_count)
    .bind(repo.archived)
    .bind(repo.fork)
    .bind(&repo.pushed_at)
    .bind(listed)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

async fn store_languages(pool: &SqlitePool, repo_id: i64, languages: &BTreeMap<String, i64>) -> Result<(), Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM gh_languages WHERE repo_id = ?1").bind(repo_id).execute(&mut *tx).await?;
    for (title, bytes) in languages {
        sqlx::query("INSERT INTO gh_languages (repo_id, title, bytes) VALUES (?1, ?2, ?3)").bind(repo_id).bind(title).bind(bytes).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}



// ------------------------------------------------------------------------------------------------------------
// the sync
// ------------------------------------------------------------------------------------------------------------

/// The repositories `github.json` talks about: the repository list and every showcase item.
fn tracked_repos(page: &GithubPage) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    page.repositories
        .iter()
        .map(|r| (r.owner.clone(), r.repo.clone()))
        .chain(page.showcase.iter().map(|s| (s.repo_ref.owner.clone(), s.repo_ref.repo.clone())))
        .filter(|(owner, repo)| !owner.is_empty() && !repo.is_empty())
        .filter(|(owner, repo)| seen.insert((owner.to_lowercase(), repo.to_lowercase())))
        .collect()
}

/// Runs for the whole lifetime of the server: one round now, then every hour (every ten minutes after a round
/// in which a request failed). `github.json` is read from `jsondb` the same way the page reads it.
pub async fn run_sync(pool: &SqlitePool, owners: Vec<String>, jsondb: Arc<JsonDB>) -> Result<(), Error> {
    for owner in &owners {
        if tokens_of(owner, environment).is_empty() {
            warn!(owner, variable = variable_of(owner), "no token for this owner and no GITHUB_TOKEN, running unauthenticated (60 requests per hour, too few for a full round)");
        }
    }

    // The hook is registered once and reads whatever snapshot is newest when a page is rendered.
    // (`on_stats_view` can only be set once: a hook that captured the numbers of one round would stay forever.)
    on_stats_view(|view| {
        let Some(live) = live() else { return };
        view.stats.total_repos = live.total_repos;
        view.stats.total_stars = live.total_stars;
        view.stats.total_forks = live.total_forks;
        view.stats.total_commits = live.total_commits;
        view.stats.languages = live.languages.clone();
        if !live.synced_at.is_empty() {
            view.set_synced(&live.synced_at);
        }
    });

    // the page shows the last known data at once, also when GitHub is not reachable after a restart
    refresh_snapshot(pool, &owners).await;

    loop {
        let page: GithubPage = jsondb.find("github.json").unwrap_or_default();
        let wait = match sync_round(pool, &owners, &tracked_repos(&page), environment).await {
            Ok(true) => ROUND_EVERY,
            Ok(false) => RETRY_AFTER_FAILURE,
            Err(e) => {
                error!(error = %e, "github sync failed");
                RETRY_AFTER_FAILURE
            }
        };
        refresh_snapshot(pool, &owners).await;
        sleep(wait).await;
    }
}

/// One round. `Ok(true)` when every request worked.
async fn sync_round(pool: &SqlitePool, owners: &[String], tracked: &[(String, String)], env: fn(&str) -> Option<String>) -> Result<bool, Error> {
    let http = http_client(Duration::from_secs(20))?;
    let now = now_rfc3339();
    let mut clean = true;

    // owners that left config.json are not listed or counted any more
    for row in sqlx::query("SELECT DISTINCT owner FROM gh_repos WHERE listed = 1").fetch_all(pool).await? {
        let owner: String = row.try_get("owner")?;
        if !owners.iter().any(|o| o.eq_ignore_ascii_case(&owner)) {
            sqlx::query("UPDATE gh_repos SET listed = 0 WHERE owner = ?1").bind(&owner).execute(pool).await?;
        }
    }
    for row in sqlx::query("SELECT owner FROM gh_owners").fetch_all(pool).await? {
        let owner: String = row.try_get("owner")?;
        if !owners.iter().any(|o| o.eq_ignore_ascii_case(&owner)) {
            sqlx::query("DELETE FROM gh_owners WHERE owner = ?1").bind(&owner).execute(pool).await?;
        }
    }

    // 1. every configured owner: repository list and commit count. A failing owner keeps its old rows.
    for owner in owners {
        info!(owner, "syncing owner");
        let tokens = tokens_of(owner, env);
        match fetch_owner_repos(&http, owner, &tokens).await {
            Ok(Some(list)) => {
                sqlx::query("UPDATE gh_repos SET listed = 0 WHERE owner = ?1").bind(owner).execute(pool).await?;
                for repo in &list {
                    upsert_repo(pool, repo, true, &now).await?;
                }
            }
            Ok(None) => {
                warn!(owner, "owner not found on GitHub, its repositories are removed");
                sqlx::query("UPDATE gh_repos SET listed = 0 WHERE owner = ?1").bind(owner).execute(pool).await?;
                clean = false;
            }
            Err(e) => {
                warn!(owner, error = %e, "repository list failed, keeping the old data");
                clean = false;
            }
        }
        match fetch_commit_count(&http, owner, &tokens).await {
            Ok(commits) => {
                sqlx::query(
                    "INSERT INTO gh_owners (owner, commits, synced_at) VALUES (?1, ?2, ?3) ON CONFLICT(owner) DO UPDATE SET commits = excluded.commits, synced_at = excluded.synced_at",
                )
                .bind(owner)
                .bind(commits)
                .bind(&now)
                .execute(pool)
                .await?;
            }
            Err(e) => {
                warn!(owner, error = %e, "commit count failed, keeping the old number");
                clean = false;
            }
        }
    }

    // 2. repositories of github.json that no owner list brought along (other accounts, organisations)
    sqlx::query("UPDATE gh_repos SET tracked = 0").execute(pool).await?;
    for (owner, repo) in tracked {
        let fresh: Option<i64> = sqlx::query_scalar("SELECT repo_id FROM gh_repos WHERE owner = ?1 AND repo = ?2 AND synced_at = ?3")
            .bind(owner)
            .bind(repo)
            .bind(&now)
            .fetch_optional(pool)
            .await?;
        if fresh.is_none() {
            match fetch_repo(&http, owner, repo, &tokens_of(owner, env)).await {
                Ok(Some(api)) => upsert_repo(pool, &api, false, &now).await?,
                Ok(None) => {
                    warn!(owner, repo, "repository named in github.json does not exist on GitHub");
                    let ids: Vec<i64> = sqlx::query_scalar("SELECT repo_id FROM gh_repos WHERE owner = ?1 AND repo = ?2").bind(owner).bind(repo).fetch_all(pool).await?;
                    delete_repos(pool, &ids).await?;
                    continue;
                }
                Err(e) => {
                    warn!(owner, repo, error = %e, "repository request failed, keeping the old data");
                    clean = false;
                }
            }
        }
        sqlx::query("UPDATE gh_repos SET tracked = 1 WHERE owner = ?1 AND repo = ?2").bind(owner).bind(repo).execute(pool).await?;
    }

    // 3. languages (every repository) and the last commit (repositories of github.json) when the repository was
    //    pushed to since they were read. Stars and forks alone do not matter here, a push does.
    let due = sqlx::query(
        "SELECT repo_id, owner, repo, pushed_at, tracked FROM gh_repos WHERE (listed = 1 OR tracked = 1) AND (details_pushed_at IS NOT pushed_at OR (tracked = 1 AND last_commit_at IS NULL AND pushed_at IS NOT NULL))",
    )
    .fetch_all(pool)
    .await?;
    for row in due {
        let (id, owner, repo): (i64, String, String) = (row.try_get("repo_id")?, row.try_get("owner")?, row.try_get("repo")?);
        let pushed_at: Option<String> = row.try_get("pushed_at")?;
        let tracked: bool = row.try_get("tracked")?;
        let tokens = tokens_of(&owner, env);

        let languages = match fetch_languages(&http, &owner, &repo, &tokens).await {
            Ok(Some(languages)) => languages,
            Ok(None) => {
                delete_repos(pool, &[id]).await?;
                continue;
            }
            Err(e) => {
                warn!(owner, repo, error = %e, "languages failed, will try again");
                clean = false;
                continue;
            }
        };
        let last_commit = if tracked {
            match fetch_last_commit(&http, &owner, &repo, &tokens).await {
                Ok(date) => Some(date),
                Err(e) => {
                    warn!(owner, repo, error = %e, "last commit failed, will try again");
                    clean = false;
                    None
                }
            }
        } else {
            Some(None)
        };

        store_languages(pool, id, &languages).await?;
        match last_commit {
            Some(date) => {
                sqlx::query("UPDATE gh_repos SET last_commit_at = COALESCE(?2, last_commit_at), details_pushed_at = ?3 WHERE repo_id = ?1").bind(id).bind(date).bind(&pushed_at).execute(pool).await?
            }
            // languages are stored, the last commit is read again next round (details_pushed_at stays behind)
            None => sqlx::query("UPDATE gh_repos SET details_pushed_at = NULL WHERE repo_id = ?1").bind(id).execute(pool).await?,
        };
    }

    // 4. what no owner list and no github.json entry names any more is gone on GitHub (deleted, renamed away, transferred)
    let gone: Vec<i64> = sqlx::query_scalar("SELECT repo_id FROM gh_repos WHERE listed = 0 AND tracked = 0").fetch_all(pool).await?;
    if !gone.is_empty() {
        info!(count = gone.len(), "removing repositories that are not listed or tracked any more");
        delete_repos(pool, &gone).await?;
    }

    if clean {
        sqlx::query("INSERT INTO gh_state (key, value) VALUES ('synced_at', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value").bind(&now).execute(pool).await?;
        info!("github sync finished");
    } else {
        warn!("github sync finished with failed requests, synced_at stays at the last complete round");
    }
    Ok(clean)
}



#[cfg(test)]
mod tests {
    use super::*;
    use sawe::tokio;
    use serde_json::{json, Value};
    use std::sync::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// What "GitHub" answers right now. The test changes it between rounds.
    #[derive(Default)]
    struct World {
        /// owner -> repositories (json as the API returns them)
        owners: BTreeMap<String, Vec<Value>>,
        /// "owner/repo" -> language bytes
        languages: BTreeMap<String, Value>,
        commits: i64,
        search_fails: bool,
        missing: Vec<String>,
    }

    fn api_repo(id: i64, owner: &str, name: &str, stars: i64, pushed: &str, fork: bool) -> Value {
        json!({ "id": id, "name": name, "owner": { "login": owner }, "description": format!("{name} description"), "language": "Rust",
                "stargazers_count": stars, "forks_count": 1, "archived": false, "fork": fork, "pushed_at": pushed })
    }

    fn respond(world: &World, path: &str) -> (u16, String) {
        let (route, _query) = path.split_once('?').unwrap_or((path, ""));
        let parts: Vec<&str> = route.trim_matches('/').split('/').collect();
        let ok = |v: Value| (200, v.to_string());
        match parts.as_slice() {
            ["users", owner, "repos"] => match world.owners.get(*owner) {
                Some(list) => ok(json!(list)),
                None => (404, "{}".into()),
            },
            ["search", "commits"] if world.search_fails => (500, "{}".into()),
            ["search", "commits"] => ok(json!({ "total_count": world.commits })),
            ["repos", owner, repo] => {
                let full = format!("{owner}/{repo}");
                let found = world.owners.values().flatten().chain(world.owners.get("*").into_iter().flatten()).find(|r| r["owner"]["login"] == *owner && r["name"] == *repo);
                match found {
                    Some(r) if !world.missing.contains(&full) => ok(r.clone()),
                    _ => (404, "{}".into()),
                }
            }
            ["repos", owner, repo, "languages"] => match world.languages.get(&format!("{owner}/{repo}")) {
                Some(v) => ok(v.clone()),
                None => (404, "{}".into()),
            },
            ["repos", owner, repo, "commits"] => ok(json!([{ "commit": { "committer": { "date": format!("2026-12-{:02}T10:00:00Z", 10 + repo.len() % 10) }, "author": null } }])).tap(owner),
            _ => (404, "{}".into()),
        }
    }

    trait Tap { fn tap(self, _: &str) -> Self; }
    impl Tap for (u16, String) { fn tap(self, _: &str) -> Self { self } }

    async fn serve(world: Arc<Mutex<World>>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else { return };
                let world = world.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 8192];
                    let n = socket.read(&mut buf).await.unwrap_or(0);
                    let request = String::from_utf8_lossy(&buf[..n]).to_string();
                    let path = request.split_whitespace().nth(1).unwrap_or("/").to_string();
                    let (status, body) = if request.contains("Bearer expired") {
                        (401, "{}".to_string())
                    } else {
                        respond(&world.lock().unwrap(), &path)
                    };
                    let reply = format!("HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
                    let _ = socket.write_all(reply.as_bytes()).await;
                });
            }
        });
        format!("http://{addr}")
    }

    async fn pool() -> SqlitePool {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        crate::helpers::apply_db_migration(&pool).await.unwrap();
        pool
    }

    async fn count(pool: &SqlitePool, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
    }

    #[tokio::test]
    async fn rounds_follow_github() {
        let world = Arc::new(Mutex::new(World::default()));
        {
            let mut w = world.lock().unwrap();
            w.owners.insert("alice".into(), vec![
                api_repo(1, "alice", "a", 5, "2026-12-01T00:00:00Z", false),
                api_repo(2, "alice", "b", 2, "2026-12-01T00:00:00Z", false),
                api_repo(4, "alice", "unstarred", 0, "2026-12-01T00:00:00Z", false),
                api_repo(9, "alice", "forked", 100, "2026-12-01T00:00:00Z", true),
            ]);
            // an organisation repo only github.json knows
            w.owners.insert("*".into(), vec![api_repo(3, "org", "c", 7, "2026-12-02T00:00:00Z", false)]);
            w.languages.insert("alice/a".into(), json!({ "Rust": 1000, "CSS": 100 }));
            w.languages.insert("alice/b".into(), json!({ "Rust": 500 }));
            w.languages.insert("alice/unstarred".into(), json!({}));
            w.languages.insert("alice/forked".into(), json!({ "C": 99999 }));
            w.languages.insert("org/c".into(), json!({ "TypeScript": 400 }));
            w.commits = 120;
        }
        // SAFETY: only this test touches these variables, before any request is made
        unsafe {
            std::env::set_var("GITHUB_API_URL", serve(world.clone()).await);
            std::env::set_var("NO_PROXY", "127.0.0.1");
            std::env::set_var("no_proxy", "127.0.0.1");
        }
        let pool = pool().await;
        let owners = vec!["alice".to_string()];
        let tracked = vec![("org".to_string(), "c".to_string()), ("alice".to_string(), "a".to_string())];

        // round 1: everything is read
        assert!(sync_round(&pool, &owners, &tracked, |_| None).await.unwrap());
        let snap = load_snapshot(&pool, &owners).await.unwrap();
        assert_eq!(snap.total_repos, 4, "a, b, c and unstarred count, the fork does not");
        let names = |snap: &Snapshot| snap.starred.iter().map(|r| format!("{} {}", r.repo, r.stars)).collect::<Vec<_>>();
        assert_eq!(names(&snap), ["c 7", "a 5", "b 2"], "own repositories by stars: no fork, none without a star");
        assert_eq!(snap.starred_total, 3);
        assert_eq!(snap.total_stars, 5 + 2 + 7);
        assert_eq!(snap.total_commits, 120);
        assert_eq!(snap.languages["Rust"], 1500);
        assert_eq!(snap.languages["TypeScript"], 400);
        assert!(!snap.languages.contains_key("C"), "fork languages are not counted");
        assert!(!snap.synced_at.is_empty());
        let synced_1 = snap.synced_at.clone();
        assert!(snap.repos.iter().find(|r| r.repo == "c").unwrap().last_commit_at.is_some(), "tracked repos get the real last commit");
        assert!(snap.repos.iter().find(|r| r.repo == "b").unwrap().last_commit_at.is_none(), "untracked repos do not need it");

        // round 2: code of a changed (no star change), b is deleted, a search error, c vanishes, a is renamed
        {
            let mut w = world.lock().unwrap();
            let list = w.owners.get_mut("alice").unwrap();
            list.retain(|r| r["name"] != "b");
            list.iter_mut().find(|r| r["name"] == "unstarred").unwrap()["stargazers_count"] = json!(30);
            list[0] = api_repo(1, "alice", "a-renamed", 5, "2026-12-05T00:00:00Z", false);
            w.languages.insert("alice/a-renamed".into(), json!({ "Rust": 3000 }));
            w.search_fails = true;
            w.missing.push("org/c".into());
        }
        std::thread::sleep(Duration::from_millis(1100));
        let tracked = vec![("org".to_string(), "c".to_string()), ("alice".to_string(), "a-renamed".to_string())];
        assert!(!sync_round(&pool, &owners, &tracked, |_| None).await.unwrap(), "the failed commit search makes the round unclean");
        let snap = load_snapshot(&pool, &owners).await.unwrap();
        assert_eq!(snap.total_repos, 2, "b is deleted, c does not exist any more");
        assert_eq!(names(&snap), ["unstarred 30", "a-renamed 5"], "new stars change the order, deleted repositories are gone");
        assert_eq!(snap.repos.len(), 3, "forked is stored but not counted: {:?}", snap.repos.iter().map(|r| &r.repo).collect::<Vec<_>>());
        assert_eq!(snap.languages.get("Rust"), Some(&3000), "languages follow the push even though the stars stayed the same");
        assert!(!snap.languages.contains_key("CSS") && !snap.languages.contains_key("TypeScript"));
        assert_eq!(snap.total_commits, 120, "the old commit count stays when the search fails");
        assert_eq!(snap.synced_at, synced_1, "synced_at only moves after a complete round");
        assert_eq!(count(&pool, "SELECT COUNT(*) FROM gh_repos WHERE repo_id = 1 AND repo = 'a-renamed'").await, 1, "a rename updates the row of the same id");
        assert_eq!(count(&pool, "SELECT COUNT(*) FROM gh_languages WHERE repo_id NOT IN (SELECT repo_id FROM gh_repos)").await, 0, "no orphaned languages");

        // round 3: all works again
        {
            let mut w = world.lock().unwrap();
            w.search_fails = false;
            w.commits = 130;
        }
        std::thread::sleep(Duration::from_millis(1100));
        assert!(sync_round(&pool, &owners, &tracked, |_| None).await.unwrap());
        let snap = load_snapshot(&pool, &owners).await.unwrap();
        assert_eq!(snap.total_commits, 130);
        assert_ne!(snap.synced_at, synced_1);
        assert!(snap.synced_at.ends_with('Z') && snap.synced_at.contains('T'), "RFC 3339: {}", snap.synced_at);

        // an expired token must not stop the cache: the next one, or none, is used
        std::thread::sleep(Duration::from_millis(1100));
        world.lock().unwrap().commits = 140;
        assert!(sync_round(&pool, &owners, &tracked, |_| Some("expired".to_string())).await.unwrap());
        let snap = load_snapshot(&pool, &owners).await.unwrap();
        assert_eq!(snap.total_commits, 140);

        let value = |variable: &str| match variable {
            "GITHUB_TOKEN_KEOKU_XYZ" => Some("own".to_string()),
            "GITHUB_TOKEN" => Some("shared".to_string()),
            _ => None,
        };
        assert_eq!(tokens_of("keoku-xyz", value), ["own", "shared"]);
        assert_eq!(tokens_of("p1mo", value), ["shared"]);

        // the page: stats hook and repositories of github.json
        publish(snap);
        let mut page: GithubPage = serde_json::from_value(json!({
            "repositories": [{ "owner": "alice", "repo": "a-renamed", "development": "blocked", "last_commit": "2000-01-01T00:00:00Z" }, { "owner": "nobody", "repo": "x" }],
            "showcase": [{ "slug": "s", "title": "S", "repoRef": { "owner": "alice", "repo": "a-renamed" } }]
        })).unwrap();
        apply_live(&mut page);
        let a = &page.repositories[0];
        assert_eq!((a.stars, a.forks), (Some(5), Some(1)));
        assert_eq!(a.description.as_deref(), Some("a-renamed description"));
        assert_eq!(a.language.as_deref(), Some("Rust"));
        assert!(a.last_commit.as_deref().unwrap().starts_with("2026-12-"), "{:?}", a.last_commit);
        assert_eq!(a.updated_at.as_deref(), Some("2026-12"));
        assert_eq!(format!("{:?}", a.development), "Blocked", "development stays what github.json says");
        assert_eq!(page.starred.len(), 2, "the starred repositories reach the page");
        assert_eq!(page.repositories[1].stars, None, "unknown repositories stay as they are");

        // the hook is registered once and still shows the newest snapshot later
        assert!(on_stats_view(|view| {
            if let Some(live) = live() {
                view.stats.total_stars = live.total_stars;
                view.set_synced(&live.synced_at);
            }
        }));
        let first = serde_json::to_value(&page).unwrap();
        assert_eq!(first["stats"]["totalStars"], 35);
        assert_eq!(first["starred"]["repositories"][0]["starsText"], "30");
        let mut next = load_snapshot(&pool, &owners).await.unwrap();
        next.total_stars = 99;
        next.synced_at = "2030-01-01T00:00:00Z".into();
        publish(next);
        let second = serde_json::to_value(&page).unwrap();
        assert_eq!(second["stats"]["totalStars"], 99, "a later snapshot reaches the page through the same hook");
        assert_eq!(second["stats"]["lastSyncedAt"], "2030-01-01T00:00:00Z");
    }
}