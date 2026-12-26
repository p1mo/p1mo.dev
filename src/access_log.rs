use std::borrow::Cow;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use sawe::salvo;
use salvo::http::header;
use salvo::http::uri::Authority;
use salvo::prelude::*;

use crate::{guests, stats, ServerKind};
use crate::visitors::address_hash;



const KEEP: usize = 500;
const PATH_MAX: usize = 200;
const NOISE: [&str; 11] = ["/assets/", "/static/", "/icons/", "/online", "/data", "/traffic", "/visitor", "/packages", "/repos", "/database", "/favicon.ico"];
const LOGGED: &str = "access_logged";



#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    pub id: u64,
    pub at: u64,
    pub site: Cow<'static, str>,
    pub method: String,
    pub path: String,
    pub status: u16,
    pub ms: u64,
    pub visitor: String,
    pub client: Cow<'static, str>,
}

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Entries {
    last: u64,
    list: VecDeque<Entry>,
}

static ENTRIES: Mutex<Option<Entries>> = Mutex::new(None);



pub fn export() -> Entries {
    ENTRIES.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

pub fn import(entries: Entries) {
    *ENTRIES.lock().unwrap_or_else(|e| e.into_inner()) = Some(entries);
}

pub fn entries() -> Vec<Entry> {
    ENTRIES.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|entries| entries.list.iter().cloned().collect()).unwrap_or_default()
}

fn push(mut entry: Entry) {
    let mut guard = ENTRIES.lock().unwrap_or_else(|e| e.into_inner());
    let entries = guard.get_or_insert_default();
    entries.last += 1;
    entry.id = entries.last;
    if entries.list.len() >= KEEP {
        entries.list.pop_front();
    }
    entries.list.push_back(entry);
}

fn site_of(depot: &Depot) -> &'static str {
    match depot.get_typed::<Arc<ServerKind>>().map(|kind| kind.as_ref()) {
        Ok(ServerKind::Parker) => "park",
        Ok(ServerKind::Stats) => "stats",
        _ => "main",
    }
}

fn note(req: &Request, depot: &Depot, res: &Response, ms: u64) {
    let path = req.uri().path();
    if NOISE.iter().any(|noise| path.starts_with(noise)) {
        return;
    }

    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
    let site = site_of(depot);
    let path: String = path.chars().take(PATH_MAX).collect();
    let visitor = address_hash(req).map_or_else(String::new, |hash| hash.to_hex()[..12].to_string());
    let host = req.headers().get(header::HOST).and_then(|value| value.to_str().ok()).or_else(|| req.uri().authority().map(Authority::as_str)).unwrap_or_default();
    let seen = guests::note(&visitor, req.headers(), host, site, &path, at);
    stats::count_visit(&seen.domain, seen.bot, at);

    let entry = Entry {
        id: 0,
        at,
        site: site.into(),
        method: req.method().to_string(),
        path,
        status: res.status_code.unwrap_or(StatusCode::OK).as_u16(),
        ms,
        visitor,
        client: seen.client,
    };

    tracing::info!("{} {} {} {} {}ms {} {}", entry.site, entry.method, entry.path, entry.status, entry.ms, entry.visitor, entry.client);
    push(entry);
}



#[handler]
pub async fn record(req: &mut Request, depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
    depot.insert(LOGGED, true);
    let started = Instant::now();
    ctrl.call_next(req, depot, res).await;
    note(req, depot, res, started.elapsed().as_millis() as u64);
}

#[handler]
pub async fn record_unrouted(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    if depot.get::<bool>(LOGGED).is_err() {
        note(req, depot, res, 0);
    }
}
