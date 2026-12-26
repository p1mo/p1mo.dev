use std::collections::BTreeMap;
use std::time::Duration;

use sawe::sqlx::{self, Row, SqlitePool};
use sawe::tokio;
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::config::Packages;
use crate::helpers::http_client;
use crate::Error;



const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const PAUSE: Duration = Duration::from_secs(1);
const TIMEOUT: Duration = Duration::from_secs(20);



#[derive(Debug, Default)]
struct Package {
    registry: &'static str,
    name: String,
    version: String,
    description: String,
    total: Option<u64>,
    days: BTreeMap<String, u64>,
}

#[derive(Deserialize)]
struct CratesUser {
    user: CratesId,
}

#[derive(Deserialize)]
struct CratesId {
    id: u64,
}

#[derive(Deserialize)]
struct CratesList {
    crates: Vec<Crate>,
}

#[derive(Deserialize)]
struct Crate {
    name: String,
    max_version: String,
    description: Option<String>,
    downloads: u64,
}

#[derive(Deserialize)]
struct CrateDownloads {
    version_downloads: Vec<CrateDay>,
    meta: CrateMeta,
}

#[derive(Deserialize)]
struct CrateMeta {
    extra_downloads: Vec<CrateDay>,
}

#[derive(Deserialize)]
struct CrateDay {
    date: String,
    downloads: u64,
}

#[derive(Deserialize)]
struct NpmSearch {
    objects: Vec<NpmObject>,
}

#[derive(Deserialize)]
struct NpmObject {
    package: NpmPackage,
}

#[derive(Deserialize)]
struct NpmPackage {
    name: String,
    version: String,
    description: Option<String>,
}

#[derive(Deserialize)]
struct NpmDownloads {
    downloads: Vec<NpmDay>,
}

#[derive(Deserialize)]
struct NpmDay {
    day: String,
    downloads: u64,
}

#[derive(Deserialize)]
struct JsrList {
    items: Vec<JsrPackage>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsrPackage {
    scope: String,
    name: String,
    description: String,
    latest_version: Option<String>,
}

#[derive(Deserialize)]
struct JsrDownloads {
    total: Vec<JsrPoint>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsrPoint {
    time_bucket: String,
    count: u64,
}

#[derive(Debug, serde::Serialize)]
pub struct Day {
    pub day: String,
    pub downloads: u64,
}

#[derive(Debug, serde::Serialize)]
pub struct Listed {
    pub registry: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub total: u64,
    pub days: Vec<Day>,
}



fn days_of(entries: impl IntoIterator<Item = (String, u64)>) -> BTreeMap<String, u64> {
    let mut days = BTreeMap::new();
    for (time, downloads) in entries {
        *days.entry(time.chars().take(10).collect()).or_default() += downloads;
    }
    days
}

async fn get<T: DeserializeOwned>(http: &reqwest::Client, url: &str) -> Result<T, Error> {
    tokio::time::sleep(PAUSE).await;
    Ok(http.get(url).send().await?.error_for_status()?.json().await?)
}

async fn crates(http: &reqwest::Client, user: &str) -> Result<Vec<Package>, Error> {
    let id = get::<CratesUser>(http, &format!("https://crates.io/api/v1/users/{user}")).await?.user.id;
    let list: CratesList = get(http, &format!("https://crates.io/api/v1/crates?user_id={id}&per_page=100")).await?;

    let mut packages = Vec::new();
    for found in list.crates {
        let history: CrateDownloads = get(http, &format!("https://crates.io/api/v1/crates/{}/downloads", found.name)).await?;
        packages.push(Package {
            registry: "crates",
            days: days_of(history.version_downloads.into_iter().chain(history.meta.extra_downloads).map(|day| (day.date, day.downloads))),
            name: found.name,
            version: found.max_version,
            description: found.description.unwrap_or_default(),
            total: Some(found.downloads),
        });
    }
    Ok(packages)
}

async fn npm(http: &reqwest::Client, maintainer: &str) -> Result<Vec<Package>, Error> {
    let list: NpmSearch = get(http, &format!("https://registry.npmjs.org/-/v1/search?text=maintainer:{maintainer}&size=100")).await?;

    let mut packages = Vec::new();
    for NpmObject { package } in list.objects {
        let history = get::<NpmDownloads>(http, &format!("https://api.npmjs.org/downloads/range/last-year/{}", package.name)).await;
        let days = match history {
            Ok(history) => days_of(history.downloads.into_iter().map(|day| (day.day, day.downloads))),
            Err(e) => {
                tracing::warn!("stats: no npm downloads for {}: {e}", package.name);
                BTreeMap::new()
            },
        };
        packages.push(Package {
            registry: "npm",
            name: package.name,
            version: package.version,
            description: package.description.unwrap_or_default(),
            total: None,
            days,
        });
    }
    Ok(packages)
}

async fn jsr(http: &reqwest::Client, scope: &str) -> Result<Vec<Package>, Error> {
    let list: JsrList = get(http, &format!("https://api.jsr.io/scopes/{scope}/packages?limit=100")).await?;

    let mut packages = Vec::new();
    for found in list.items {
        let history: JsrDownloads = get(http, &format!("https://api.jsr.io/scopes/{}/packages/{}/downloads", found.scope, found.name)).await?;
        packages.push(Package {
            registry: "jsr",
            name: format!("@{}/{}", found.scope, found.name),
            version: found.latest_version.unwrap_or_default(),
            description: found.description,
            total: None,
            days: days_of(history.total.into_iter().map(|point| (point.time_bucket, point.count))),
        });
    }
    Ok(packages)
}

async fn store(pool: &SqlitePool, package: &Package) -> Result<(), Error> {
    sqlx::query("INSERT INTO stats_packages (registry, name, version, description, total) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (registry, name) DO UPDATE SET version = excluded.version, description = excluded.description, total = excluded.total")
        .bind(package.registry)
        .bind(&package.name)
        .bind(&package.version)
        .bind(&package.description)
        .bind(package.total.map(|total| total as i64))
        .execute(pool)
        .await?;

    for (day, downloads) in &package.days {
        sqlx::query("INSERT INTO stats_downloads (registry, name, day, downloads) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (registry, name, day) DO UPDATE SET downloads = excluded.downloads")
            .bind(package.registry)
            .bind(&package.name)
            .bind(day)
            .bind(*downloads as i64)
            .execute(pool)
            .await?;
    }
    Ok(())
}

async fn keep(pool: &SqlitePool, registry: &str, packages: Result<Vec<Package>, Error>) -> Result<(), Error> {
    match packages {
        Ok(packages) => {
            for package in &packages {
                store(pool, package).await?;
            }
        },
        Err(e) => tracing::warn!("stats: {registry} packages not updated, keeping the old data: {e}"),
    }
    Ok(())
}

async fn sync_all(pool: &SqlitePool, owners: &Packages) -> Result<(), Error> {
    let http = http_client(TIMEOUT)?;

    for user in &owners.crates {
        keep(pool, "crates", crates(&http, user).await).await?;
    }
    for maintainer in &owners.npm {
        keep(pool, "npm", npm(&http, maintainer).await).await?;
    }
    for scope in &owners.jsr {
        keep(pool, "jsr", jsr(&http, scope).await).await?;
    }
    Ok(())
}

pub fn sync(pool: SqlitePool, owners: Packages) {
    tokio::spawn(async move {
        loop {
            if let Err(e) = sync_all(&pool, &owners).await {
                tracing::warn!("stats: packages not stored: {e}");
            }
            tokio::time::sleep(EVERY).await;
        }
    });
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<Listed>, Error> {
    let mut packages = Vec::new();
    let rows = sqlx::query("SELECT registry, name, version, description, total, (SELECT COALESCE(SUM(downloads), 0) FROM stats_downloads d WHERE d.registry = p.registry AND d.name = p.name) AS counted FROM stats_packages p ORDER BY registry, name")
        .fetch_all(pool)
        .await?;

    for row in rows {
        let registry: String = row.try_get("registry")?;
        let name: String = row.try_get("name")?;
        let days = sqlx::query("SELECT day, downloads FROM stats_downloads WHERE registry = ?1 AND name = ?2 ORDER BY day")
            .bind(&registry)
            .bind(&name)
            .fetch_all(pool)
            .await?
            .iter()
            .map(|day| Ok(Day { day: day.try_get("day")?, downloads: day.try_get::<i64, _>("downloads")? as u64 }))
            .collect::<Result<Vec<_>, Error>>()?;

        let total = row.try_get::<Option<i64>, _>("total")?.unwrap_or(row.try_get::<i64, _>("counted")?);
        packages.push(Listed {
            registry,
            name,
            version: row.try_get("version")?,
            description: row.try_get("description")?,
            total: total as u64,
            days,
        });
    }
    Ok(packages)
}



#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn reads_the_downloads_of_every_registry() {
        let npm: NpmDownloads = serde_json::from_str(r#"{"package":"a","downloads":[{"downloads":186,"day":"2026-12-19"}]}"#).unwrap();
        assert_eq!(npm.downloads[0].downloads, 186);

        let jsr: JsrDownloads = serde_json::from_str(r#"{"total":[{"timeBucket":"2026-12-19T00:00:00Z","kind":"npm_tarball","count":1},{"timeBucket":"2026-12-19T06:00:00Z","kind":"jsr_meta","count":3}],"recentVersions":[]}"#).unwrap();
        let days = days_of(jsr.total.into_iter().map(|point| (point.time_bucket, point.count)));
        assert_eq!(days.into_iter().collect::<Vec<_>>(), [("2026-12-19".to_string(), 4)]);

        let crates: CrateDownloads = serde_json::from_str(r#"{"version_downloads":[{"version":1,"downloads":3,"date":"2026-12-13"}],"meta":{"extra_downloads":[{"date":"2026-12-13","downloads":2}]}}"#).unwrap();
        let days = days_of(crates.version_downloads.into_iter().chain(crates.meta.extra_downloads).map(|day| (day.date, day.downloads)));
        assert_eq!(days["2026-12-13"], 5);
    }

}
