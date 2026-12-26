use crate::{Error, JsonDBDepotExt, AssetsKind};
use sawe::TemplatesDepotExt;

use sawe::salvo;
use salvo::prelude::*;



use crate::helpers::references::{ parsed_stats, default_stats, languages_by_size, day_of, inline_code, compact, compact_text, slug, synced_label, rfc3339_utc, VIEW_HOOK };

use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize, Serializer};


use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};   // zu den imports







#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct References {
    #[serde(deserialize_with = "parsed_stats", default = "default_stats")]
    pub stats: Stats,
    pub repositories: Vec<Repository>,
    pub timeline: Vec<TimelineEntry>,
    pub showcase: Vec<ShowcaseItem>,
    pub references: Vec<Reference>,
    /// Own repositories with stars, most stars first. Not part of `references.json`, [`crate::github::apply_live`] fills it.
    #[serde(skip)]
    pub starred: Vec<StarredRepo>,
    #[serde(skip)]
    pub starred_total: i64,
}

impl References {
    pub fn repository(&self, repo_ref: &RepoRef) -> Option<&Repository> {
        self.repositories.iter().find(|r| r.owner == repo_ref.owner && r.repo == repo_ref.repo)
    }

    /// The own state of an item, or the state of its repository.
    pub fn development_of(&self, item: &ShowcaseItem) -> Option<Development> {
        item.development.or_else(|| self.repository(&item.repo_ref).map(|r| r.development))
    }
}







#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Stats {
    pub total_repos: i64,
    pub total_stars: i64,
    pub total_forks: i64,
    pub total_commits: i64,
    /// Any unit, only the proportions count. Serialized as a list, biggest first.
    #[serde(serialize_with = "languages_by_size")]
    pub languages: BTreeMap<String, i64>,
    pub last_synced_at: String,
    /// More numbers (`"Followers": 12`), shown as tiles after the fixed ones.
    pub extra: Option<BTreeMap<String, i64>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RepoRef {
    pub owner: String,
    pub repo: String,
}



/// Development state of a project or repository, written in `snake_case` (`in_development`).
/// A value this enum does not know becomes [`Development::Unknown`] instead of failing the parse.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Development {
    /// Project is being planned.
    Planning,
    /// Project has been proposed but not started.
    Proposed,
    /// Development is planned for the future.
    Upcoming,
    /// Actively being developed.
    #[default]
    Active,
    /// Currently under development.
    InDevelopment,
    /// Work is in progress.
    InProgress,
    /// Temporarily paused.
    OnHold,
    /// Development intentionally stopped temporarily.
    Paused,
    /// Development blocked by an issue or dependency.
    Blocked,
    /// Primarily maintaining existing functionality.
    Maintenance,
    /// Only essential maintenance.
    LimitedMaintenance,
    /// Development completed.
    Completed,
    /// Officially released.
    Released,
    /// Stable and not actively developed.
    Stable,
    /// Archived and no longer maintained.
    Archived,
    /// No longer recommended for use.
    Deprecated,
    /// Development permanently stopped.
    Discontinued,
    /// Project cancelled before completion.
    Cancelled,
    /// Project abandoned without further development.
    Abandoned,
    /// Experimental, potentially unstable development.
    Experimental,
    /// Proof of concept implementation.
    ProofOfConcept,
    /// Prototype or early implementation.
    Prototype,
    /// Public or private beta phase.
    Beta,
    /// Early testing phase.
    Alpha,
    /// Any value this enum does not know yet.
    #[serde(other)]
    Unknown,
}

impl Development {
    pub fn label(self) -> &'static str {
        match self {
            Self::Planning => "Planning",
            Self::Proposed => "Proposed",
            Self::Upcoming => "Upcoming",
            Self::Active => "Active",
            Self::InDevelopment => "In development",
            Self::InProgress => "In progress",
            Self::OnHold => "On hold",
            Self::Paused => "Paused",
            Self::Blocked => "Blocked",
            Self::Maintenance => "Maintenance",
            Self::LimitedMaintenance => "Limited maintenance",
            Self::Completed => "Completed",
            Self::Released => "Released",
            Self::Stable => "Stable",
            Self::Archived => "Archived",
            Self::Deprecated => "Deprecated",
            Self::Discontinued => "Discontinued",
            Self::Cancelled => "Cancelled",
            Self::Abandoned => "Abandoned",
            Self::Experimental => "Experimental",
            Self::ProofOfConcept => "Proof of concept",
            Self::Prototype => "Prototype",
            Self::Beta => "Beta",
            Self::Alpha => "Alpha",
            Self::Unknown => "",
        }
    }

    /// The colour family the page styles with `data-dev`: active, early, paused, stable, ended, archived or unknown.
    pub fn tone(self) -> &'static str {
        match self {
            Self::Active | Self::InDevelopment | Self::InProgress => "active",
            Self::Planning
            | Self::Proposed
            | Self::Upcoming
            | Self::Experimental
            | Self::ProofOfConcept
            | Self::Prototype
            | Self::Alpha
            | Self::Beta => "early",
            Self::OnHold | Self::Paused | Self::Blocked => "paused",
            Self::Maintenance | Self::LimitedMaintenance | Self::Completed | Self::Released | Self::Stable => "stable",
            Self::Deprecated | Self::Discontinued | Self::Cancelled | Self::Abandoned => "ended",
            Self::Archived => "archived",
            Self::Unknown => "unknown",
        }
    }
}



/// Only `owner` and `repo` are required, the page leaves out whatever is missing.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Repository {
    pub owner: String,
    pub repo: String,
    pub featured: bool,
    pub development: Development,
    /// ISO 8601, for example "2026-12-14T12:00:00Z".
    #[serde(alias = "last_commit")]
    pub last_commit: Option<String>,
    pub description: Option<String>,
    pub language: Option<String>,
    pub stars: Option<u64>,
    pub forks: Option<u64>,
    /// Already formatted for the page, for example "2026-12".
    pub updated_at: Option<String>,
}



/// One of the own repositories that has stars on GitHub.
#[derive(Debug, Clone, Default, Serialize)]
pub struct StarredRepo {
    pub owner: String,
    pub repo: String,
    pub description: Option<String>,
    pub language: Option<String>,
    pub stars: i64,
    pub archived: bool,
}



#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TimelineEntry {
    pub date: String,
    pub title: String,
    pub description: String,
    /// "milestone" and "launch" get a filled dot, "release" a green one.
    #[serde(rename = "type")]
    pub kind: String,
    pub link: String,
}



#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PackageLink {
    pub label: String,
    pub icon: String,
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShowcaseItem {
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub problem: String,
    pub solution: String,
    #[serde(alias = "stack")]
    pub tags: Vec<String>,
    pub repo_ref: RepoRef,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub development: Option<Development>,
    pub live_url: String,
    pub install: String,
    pub packages: Vec<PackageLink>,
    pub screenshots: Vec<String>,
    pub featured: bool,
    /// Items without one come last, in the order they are written.
    pub order: Option<i32>,
}



#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Reference {
    pub title: String,
    pub url: String,
    pub image: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub note: String,
}






impl Serialize for References {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut featured_first: Vec<&Repository> = self.repositories.iter().collect();
        featured_first.sort_by_key(|repo| !repo.featured);
        let repositories: Vec<RepositoryView> = featured_first.into_iter().map(RepositoryView::new).collect();

        let mut groups: Vec<RepositoryGroup> = Vec::new();
        for repo in &repositories {
            match groups.iter_mut().find(|group| group.owner == repo.repo.owner) {
                Some(group) => group.repositories.push(repo.clone()),
                None => groups.push(RepositoryGroup {
                    owner: &repo.repo.owner,
                    count: 0,
                    active: 0,
                    repositories: vec![repo.clone()],
                }),
            }
        }
        for group in &mut groups {
            group.count = group.repositories.len();
            group.active = group.repositories.iter().filter(|repo| repo.development_tone == "active").count();
        }

        let mut by_order: Vec<&ShowcaseItem> = self.showcase.iter().collect();
        by_order.sort_by_key(|item| item.order.unwrap_or(i32::MAX));
        let showcase: Vec<ShowcaseView> = by_order.into_iter().map(|item| ShowcaseView::new(self, item)).collect();

        let mut state = serializer.serialize_struct("References", 7)?;
        state.serialize_field("stats", &StatsView::new(&self.stats))?;
        state.serialize_field("repositories", &repositories)?;
        state.serialize_field("repositoryGroups", &groups)?;
        state.serialize_field("timeline", &self.timeline)?;
        state.serialize_field("showcase", &showcase)?;
        state.serialize_field("references", &self.references)?;
        state.serialize_field("starred", &StarredView::new(&self.starred, self.starred_total))?;
        state.end()
    }
}





#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsView {
    #[serde(flatten)]
    pub stats: Stats,
    pub last_synced_label: String,
    /// The number tiles on top, ready for the page: `1956` is `1.9K`. Built after the hook, from `stats` and `extra`.
    pub tiles: Vec<Tile>,
}

impl StatsView {
    fn new(stats: &Stats) -> Self {
        let mut view = Self { stats: stats.clone(), last_synced_label: synced_label(&stats.last_synced_at), tiles: Vec::new() };
        if let Some(hook) = VIEW_HOOK.get() {
            let (synced, label) = (view.stats.last_synced_at.clone(), view.last_synced_label.clone());
            hook(&mut view);
            // the label follows the time again unless the hook wrote the label itself
            if view.last_synced_label == label && view.stats.last_synced_at != synced {
                view.last_synced_label = synced_label(&view.stats.last_synced_at);
            }
        }
        let stats = &view.stats;
        let fixed = [
            ("Repositories", stats.total_repos),
            ("Stars", stats.total_stars),
            ("Forks", stats.total_forks),
            ("Commits", stats.total_commits),
        ];
        view.tiles = fixed
            .into_iter()
            .chain(stats.extra.iter().flatten().map(|(label, &value)| (label.as_str(), value)))
            .filter_map(|(label, value)| Tile::new(label, value))
            .collect();
        view
    }

    /// Sets the sync time (`2026-12-14T12:00:00Z`) and the label that goes with it.
    #[allow(unused)]
    pub fn set_synced(&mut self, rfc3339_utc: &str) {
        self.stats.last_synced_at = rfc3339_utc.to_string();
        self.last_synced_label = synced_label(rfc3339_utc);
    }

    /// Sync time = now (UTC).
    #[allow(unused)]
    pub fn set_synced_now(&mut self) {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
        self.set_synced(&rfc3339_utc(seconds));
    }
}





/// One number tile. `text` is what the page shows (`2.8K`), `whole` and `tenth` are what the count-up runs to.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tile {
    pub label: String,
    pub value: i64,
    pub text: String,
    pub whole: i64,
    pub tenth: i64,
    pub has_tenth: bool,
    pub suffix: &'static str,
}

impl Tile {
    pub fn new(label: &str, value: i64) -> Option<Self> {
        (value > 0).then(|| {
            let (whole, tenth, suffix) = compact(value);
            Self { label: label.to_string(), value, text: compact_text(value), whole, tenth: tenth.unwrap_or(0), has_tenth: tenth.is_some(), suffix }
        })
    }
}





#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryView<'a> {
    #[serde(flatten)]
    pub repo: &'a Repository,
    pub development_label: &'static str,
    pub development_tone: &'static str,
    pub last_commit_date: Option<String>,
    /// The name the stylesheet knows the language by.
    pub language_slug: Option<String>,
}

impl<'a> RepositoryView<'a> {
    fn new(repo: &'a Repository) -> Self {
        Self {
            repo,
            development_label: repo.development.label(),
            development_tone: repo.development.tone(),
            last_commit_date: repo.last_commit.as_deref().map(day_of),
            language_slug: repo.language.as_deref().map(slug),
        }
    }
}

/// The starred repositories as the page shows them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StarredView<'a> {
    pub total: i64,
    pub repositories: Vec<StarredRepoView<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StarredRepoView<'a> {
    #[serde(flatten)]
    pub repo: &'a StarredRepo,
    pub language_slug: Option<String>,
    /// `94.2K`
    pub stars_text: String,
    /// Length of the meter in tiles, 1 to [`StarredView::TILES`]. The square root keeps small repositories visible.
    pub level: i64,
}

impl<'a> StarredView<'a> {
    pub const TILES: i64 = 24;

    fn new(starred: &'a [StarredRepo], total: i64) -> Self {
        let most = starred.iter().map(|repo| repo.stars).max().unwrap_or(0).max(1) as f64;
        let repositories = starred
            .iter()
            .map(|repo| StarredRepoView {
                repo,
                language_slug: repo.language.as_deref().map(slug),
                stars_text: compact_text(repo.stars),
                level: (((repo.stars.max(0) as f64 / most).sqrt() * Self::TILES as f64).round() as i64).max(1),
            })
            .collect();
        Self { total, repositories }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryGroup<'a> {
    pub owner: &'a str,
    pub count: usize,
    pub active: usize,
    pub repositories: Vec<RepositoryView<'a>>,
}







#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShowcaseView<'a> {
    #[serde(flatten)]
    pub item: &'a ShowcaseItem,
    /// "UFS - Unified File System" is shown as "UFS" with "Unified File System" under it.
    pub title_main: &'a str,
    pub title_sub: &'a str,
    pub summary_html: String,
    pub status: Option<RepoStatus>,
}

impl<'a> ShowcaseView<'a> {
    fn new(data: &References, item: &'a ShowcaseItem) -> Self {
        let (main, sub) = item.title.split_once(" - ").unwrap_or((item.title.as_str(), ""));
        let status = data.development_of(item).map(|development| RepoStatus {
            label: development.label(),
            tone: development.tone(),
            last_commit_date: data.repository(&item.repo_ref).and_then(|repo| repo.last_commit.as_deref()).map(day_of),
        });
        Self {
            item,
            title_main: main.trim(),
            title_sub: sub.trim(),
            summary_html: inline_code(&item.summary),
            status,
        }
    }
}


#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoStatus {
    pub label: &'static str,
    pub tone: &'static str,
    pub last_commit_date: Option<String>,
}



#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Language<'a> {
    pub name: &'a str,
    pub slug: String,
    pub value: i64,
    pub percent: i64,
    /// What the legend prints for every language: `42%`, and `<1%` for a sliver that rounds to 0.
    pub percent_label: String,
    /// The size for the legend, the values are bytes (GitHub languages API): `12.4 KB`.
    pub value_label: String,
}













#[sawe::sitemap(
    name = "References",
    description = "A curated collection of useful resources, tools, websites, and references related to p1mo's work.",
    changefreq = "weekly",
    priority = 1,
    lastmod = "2026-12-14",
)]
#[handler]
pub async fn init_default(depot: &mut Depot) -> Result<Text<String>, Error> {

    let monitor = depot.get_typed::<crate::usage::Monitor>().unwrap();

    let mut refs = depot.find_db::<References>("references.json").unwrap();

    // stars, forks, description, language and last commit of the repositories come live from the github tables
    crate::github::apply_live(&mut refs);

    

    let template = depot.tpl_render(AssetsKind::Templates, "references/base.hbs", &serde_json::json!(refs))?;

    Ok(Text::Html(depot.tpl_render(AssetsKind::Entrys, "index.html", &serde_json::json!({
        "content": template,
        "version": format!("v{}", env!("CARGO_PKG_VERSION")),
        "online": monitor.online(),
        "uptime": &monitor.uptime_display(),
        "cpu_usage": &monitor.cpu_as_string(),
        "cpu_cores": &monitor.cores_as_string(),
        "ram_usage": &monitor.ram_as_string(),
        "perc_usage": &monitor.ram_percent_as_string(),
    }))?))
}