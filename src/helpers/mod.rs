mod sql_querys;

pub mod references;





use std::collections::HashMap;
use std::sync::RwLock;
use std::sync::OnceLock;
use std::time::Duration;



use sawe::sqlx;
use reqwest::Client;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;




static WWW_PORT: OnceLock<i16> = OnceLock::new();
static HTTP_CLIENTS: OnceLock<RwLock<HashMap<Duration, Client>>> = OnceLock::new();



#[allow(unused)]
pub fn get_public_port() -> i16 {
    WWW_PORT.get().unwrap().clone()
}

pub fn set_public_port(port: i16) -> i16 {
    WWW_PORT.get_or_init(|| port).clone()
}





pub fn key(input: usize) -> u8 {
    let binding = std::env::var("P1MO_SECRET").unwrap();
    let k = binding.as_bytes();
    k[input % k.len()]
}

#[allow(unused)]
pub fn encode(input: &str) -> String {
    let encoded: Vec<u8> = input.as_bytes().iter().enumerate().map(|(i, byte)| byte ^ key(i)).collect();
    STANDARD.encode(encoded)
}

#[allow(unused)]
pub fn decode(input: &str) -> Result<String, String> {
    let decoded = STANDARD.decode(input).map_err(|e| e.to_string())?;
    let original: Vec<u8> = decoded.iter().enumerate().map(|(i, byte)| byte ^ key(i)).collect();
    String::from_utf8(original).map_err(|e| e.to_string())
}





pub fn http_client(timeout: Duration) -> Result<Client, reqwest::Error> {
    let clients = HTTP_CLIENTS.get_or_init(|| RwLock::new(HashMap::new()));

    // Return an existing client if available.
    if let Some(client) = clients
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(&timeout)
    {
        return Ok(client.clone());
    }

    // Create a new client outside the write lock.
    let client = Client::builder()
        .user_agent(format!("p1mo-http/{}", env!("CARGO_PKG_VERSION")))
        .timeout(timeout)
        .build()?;

    // Cache it, or reuse a client another thread created meanwhile.
    let mut clients = clients
        .write()
        .unwrap_or_else(|e| e.into_inner());

    Ok(clients
        .entry(timeout)
        .or_insert(client)
        .clone())
}



pub async fn apply_db_migration(pool: &sawe::sqlx::SqlitePool) -> Result<(), crate::Error> {
    let migrations = sawe::bind_dir!("_migrations");
    let matcher = {
        let mut glob_set = globset::GlobSetBuilder::new();
        glob_set.add(globset::Glob::new("*.sql")?);
        glob_set.add(globset::Glob::new("**/*.sql")?);
        glob_set.build()?
    };
    let mut conn = pool.acquire().await?;
    for entry in migrations {
        let path = entry.path();
        if matcher.is_match(&path) {
            tracing::debug!("sqlx injects: {}", path.display().to_string());
            let raw = entry.content()?;
            let querys = sql_querys::split_sql_queries(str::from_utf8(&raw)?);
            for query in querys {
                sqlx::raw_sql(sql_querys::trusted_sql(query)).execute(&mut *conn).await?;
            }
        }
    }
    Ok(())
}
