use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use sawe::sqlx::{self, SqlitePool};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::{access_log, guests, Error};

use super::auth::Auth;



static WRITTEN: LazyLock<Mutex<HashMap<&'static str, blake3::Hash>>> = LazyLock::new(Mutex::default);



async fn write<T: Serialize>(pool: &SqlitePool, name: &'static str, value: &T) -> Result<(), Error> {
    let text = serde_json::to_string(value)?;
    let hash = blake3::hash(text.as_bytes());
    if WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).get(name) == Some(&hash) {
        return Ok(());
    }

    sqlx::query("INSERT INTO stats_state (name, value) VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET value = excluded.value")
        .bind(name)
        .bind(text)
        .execute(pool)
        .await?;
    WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).insert(name, hash);
    Ok(())
}

async fn read<T: DeserializeOwned>(pool: &SqlitePool, name: &str) -> Result<Option<T>, Error> {
    let text = sqlx::query_scalar::<_, String>("SELECT value FROM stats_state WHERE name = ?1")
        .bind(name)
        .fetch_optional(pool)
        .await?;
    Ok(text.map(|text| serde_json::from_str(&text)).transpose()?)
}

pub async fn save(pool: &SqlitePool, auth: &Auth) -> Result<(), Error> {
    write(pool, "visitors", &guests::export()).await?;
    write(pool, "console", &access_log::export()).await?;
    write(pool, "security", &auth.export()).await
}

pub async fn restore(pool: &SqlitePool, auth: &Auth) -> Result<(), Error> {
    if let Some(visitors) = read(pool, "visitors").await? {
        guests::import(visitors);
    }
    if let Some(console) = read(pool, "console").await? {
        access_log::import(console);
    }
    if let Some(security) = read(pool, "security").await? {
        auth.import(security);
    }
    Ok(())
}
