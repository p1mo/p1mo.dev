-- legacy cache tables (stars/forks only, never refreshed correctly). Replaced by gh_* in 01_create.sql.
DROP TABLE IF EXISTS github_languages;
DROP TABLE IF EXISTS github_commits;
DROP TABLE IF EXISTS github_repos;
-- starred repositories of other people, not used any more (the page lists the own ones from gh_repos)
DROP TABLE IF EXISTS gh_starred_by;
DROP TABLE IF EXISTS gh_starred;
