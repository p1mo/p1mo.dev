use crate::Error;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Config {
    pub host: String,
    pub port: i16,
    pub acme: AcmeConfig,
    pub parker: Option<Parker>,
    pub stats: Option<Stats>,
    pub packages: Option<Packages>,
    pub github: Vec<String>,
    pub domains: Vec<Vec<String>>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Parker {
    pub host: String,
    pub port: i16,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Stats {
    pub host: String,
    pub port: i16,
    pub database_limit_mb: Option<u64>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Packages {
    #[serde(default)]
    pub crates: Vec<String>,
    #[serde(default)]
    pub npm: Vec<String>,
    #[serde(default)]
    pub jsr: Vec<String>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct AcmeConfig {
    pub email: String,
    pub cache_path: String,
    pub staging: bool,
}

pub fn load_config<P>(path: P) -> Result<Config, Error>
where 
    P: AsRef<std::path::Path>
{
    Ok(serde_json::from_slice(std::fs::read(path.as_ref())?.as_slice())?)
}