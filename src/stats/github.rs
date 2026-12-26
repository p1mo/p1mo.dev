use crate::github::{live, Snapshot};
use crate::helpers::github::synced_label;



#[derive(Debug, serde::Serialize)]
pub struct Repository {
    owner: String,
    repo: String,
    language: Option<String>,
    stars: i64,
    forks: i64,
    updated_at: Option<String>,
}

#[derive(Debug, serde::Serialize)]
pub struct Language {
    name: String,
    bytes: i64,
}

#[derive(Debug, serde::Serialize)]
pub struct Github {
    synced: String,
    repos: i64,
    stars: i64,
    forks: i64,
    commits: i64,
    languages: Vec<Language>,
    repositories: Vec<Repository>,
}

impl From<&Snapshot> for Github {

    fn from(snapshot: &Snapshot) -> Self {
        let mut languages: Vec<Language> = snapshot.languages.iter().map(|(name, &bytes)| Language { name: name.clone(), bytes }).collect();
        languages.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));

        let mut repositories: Vec<Repository> = snapshot.repos.iter().map(|repo| Repository {
            owner: repo.owner.clone(),
            repo: repo.repo.clone(),
            language: repo.language.clone(),
            stars: repo.stars,
            forks: repo.forks,
            updated_at: repo.last_commit_at.clone().or_else(|| repo.pushed_at.clone()),
        }).collect();
        repositories.sort_by(|a, b| b.stars.cmp(&a.stars).then_with(|| b.updated_at.cmp(&a.updated_at)));

        Self {
            synced: synced_label(&snapshot.synced_at),
            repos: snapshot.total_repos,
            stars: snapshot.total_stars,
            forks: snapshot.total_forks,
            commits: snapshot.total_commits,
            languages,
            repositories,
        }
    }

}



pub fn cached() -> Option<Github> {
    live().map(|snapshot| Github::from(snapshot.as_ref()))
}
