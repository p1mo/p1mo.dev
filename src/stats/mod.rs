mod auth;
mod github;
mod history;

use std::time::Instant;

use crate::{access_log, guests, AssetsKind, Error};
use crate::config::Config;
use crate::usage::{Monitor, Usage};
use crate::visitors::{address_hash, Online};

use sawe::TemplatesDepotExt;

use sawe::salvo;
use salvo::http::header::{self, HeaderValue};
use salvo::prelude::*;
use salvo::rate_limiter::{BasicQuota, FixedGuard, MokaStore, RateLimiter};
use salvo::writing::Redirect;

pub use auth::Auth;
pub use history::History;



const COOKIE: &str = "__Host-stats";



#[derive(Debug, Clone, serde::Serialize)]
pub struct Domain {
    pub host: String,
    pub target: String,
    pub serves: &'static str,
}

#[derive(Clone)]
pub struct Domains(pub Vec<Domain>);

pub fn domains(conf: &Config) -> Domains {
    let parker = conf.parker.as_ref().map(|park| park.port);
    let stats = conf.stats.as_ref().map(|stats| stats.port);

    Domains(conf.domains.iter().filter_map(|domain| {
        let [host, target] = domain.as_slice() else {
            return None;
        };
        let port = url::Url::parse(target).ok().and_then(|url| url.port_or_known_default()).and_then(|port| i16::try_from(port).ok());
        let serves = match port {
            Some(port) if port == conf.port => "website",
            Some(port) if Some(port) == parker => "domain park",
            Some(port) if Some(port) == stats => "stats",
            _ => "external",
        };
        Some(Domain { host: host.clone(), target: target.clone(), serves })
    }).collect())
}



#[derive(serde::Serialize)]
struct Server {
    uptime: String,
    cpu: String,
    cores: usize,
    ram: String,
    ram_total: String,
}

#[derive(serde::Serialize)]
struct Board {
    online: Online,
    server: Server,
    history: Vec<history::Sample>,
    domains: Vec<Domain>,
    github: Option<github::Github>,
    blocks: Vec<auth::Block>,
    attempts: Vec<auth::Event>,
    log: Vec<access_log::Entry>,
    visitors: Vec<guests::Record>,
}



fn session_token(req: &Request) -> Option<&str> {
    req.headers()
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| pair.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

fn is_logged_in(req: &Request, auth: &Auth) -> bool {
    session_token(req).is_some_and(|token| auth.has_session(token, Instant::now()))
}

fn from_this_site(req: &Request) -> bool {
    req.headers().get("sec-fetch-site").is_none_or(|site| site == "same-origin" || site == "none")
}

fn visitor(req: &Request) -> blake3::Hash {
    address_hash(req).unwrap_or_else(|| blake3::hash(b"unknown"))
}

fn set_cookie(res: &mut Response, token: &str, max_age: u64) -> Result<(), Error> {
    let cookie = format!("{COOKIE}={token}; Path=/; Max-Age={max_age}; Secure; HttpOnly; SameSite=Strict");
    let value = HeaderValue::from_str(&cookie).map_err(|e| Error::Other(e.to_string()))?;
    res.headers_mut().append(header::SET_COOKIE, value);
    Ok(())
}

fn login_page(depot: &Depot, message: &str) -> Result<Text<String>, Error> {
    Ok(Text::Html(depot.tpl_render(AssetsKind::Entrys, "login.html", &serde_json::json!({
        "message": message,
        "version": format!("v{}", env!("CARGO_PKG_VERSION")),
    }))?))
}

fn blocked_message(res: &mut Response, wait: std::time::Duration) -> String {
    let seconds = wait.as_secs().max(1);
    res.status_code(StatusCode::TOO_MANY_REQUESTS);
    res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(seconds));
    format!("Too many wrong keys. Try again in {} min.", seconds.div_ceil(60))
}



#[handler]
async fn private(res: &mut Response) {
    let headers = res.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    headers.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
}

#[handler]
async fn page(req: &mut Request, depot: &mut Depot, res: &mut Response) -> Result<(), Error> {
    let auth = depot.get_typed::<Auth>().map_err(|_| Error::Other("stats auth missing".to_string()))?;

    if !is_logged_in(req, auth) {
        let message = match auth.blocked(visitor(req), Instant::now()) {
            Some(wait) => blocked_message(res, wait),
            None => String::new(),
        };
        res.render(login_page(depot, &message)?);
        return Ok(());
    }

    res.render(Text::Html(depot.tpl_render(AssetsKind::Entrys, "stats.html", &serde_json::json!({
        "version": format!("v{}", env!("CARGO_PKG_VERSION")),
    }))?));
    Ok(())
}

#[handler]
async fn login(req: &mut Request, depot: &mut Depot, res: &mut Response) -> Result<(), Error> {
    if !from_this_site(req) {
        res.status_code(StatusCode::FORBIDDEN);
        res.render(Text::Plain("forbidden"));
        return Ok(());
    }

    let key = req.form::<String>("key").await.unwrap_or_default();
    let auth = depot.get_typed::<Auth>().map_err(|_| Error::Other("stats auth missing".to_string()))?;
    let now = Instant::now();

    match auth.check(visitor(req), &key, now) {
        auth::Check::Granted => {
            set_cookie(res, &auth.open_session(now)?, auth::SESSION.as_secs())?;
            res.render(Redirect::other("/"));
        },
        auth::Check::Denied(left) => {
            res.status_code(StatusCode::UNAUTHORIZED);
            res.render(login_page(depot, &format!("Wrong key. {left} tries left."))?);
        },
        auth::Check::Blocked(wait) => {
            let message = blocked_message(res, wait);
            res.render(login_page(depot, &message)?);
        },
    }
    Ok(())
}

#[handler]
async fn logout(req: &mut Request, depot: &mut Depot, res: &mut Response) -> Result<(), Error> {
    let auth = depot.get_typed::<Auth>().map_err(|_| Error::Other("stats auth missing".to_string()))?;

    if from_this_site(req) {
        if let Some(token) = session_token(req) {
            auth.close_session(token);
        }
        set_cookie(res, "", 0)?;
    }
    res.render(Redirect::other("/"));
    Ok(())
}

#[handler]
async fn data(req: &mut Request, depot: &mut Depot, res: &mut Response) -> Result<(), Error> {
    let auth = depot.get_typed::<Auth>().map_err(|_| Error::Other("stats auth missing".to_string()))?;
    let bearer = req.headers().get(header::AUTHORIZATION).and_then(|value| value.to_str().ok()).and_then(|value| value.strip_prefix("Bearer "));

    let allowed = match bearer {
        Some(key) => match auth.check(visitor(req), key, Instant::now()) {
            auth::Check::Granted => true,
            auth::Check::Denied(_) => false,
            auth::Check::Blocked(wait) => {
                let message = blocked_message(res, wait);
                res.render(Text::Plain(message));
                return Ok(());
            },
        },
        None => is_logged_in(req, auth),
    };

    if !allowed {
        res.status_code(StatusCode::UNAUTHORIZED);
        res.render(Text::Plain("unauthorized"));
        return Ok(());
    }

    let (Ok(monitor), Ok(history), Ok(domains)) = (depot.get_typed::<Monitor>(), depot.get_typed::<History>(), depot.get_typed::<Domains>()) else {
        return Err(Error::Other("stats data missing".to_string()));
    };
    let usage = monitor.get();

    res.render(Json(Board {
        online: monitor.online(),
        server: Server {
            uptime: monitor.uptime_display(),
            cpu: monitor.cpu_as_string(),
            cores: usage.cpu_cores,
            ram: usage.ram_used_display(),
            ram_total: Usage::format_bytes(usage.ram_total),
        },
        history: history.until_now(monitor, history::Range::named(&req.query::<String>("range").unwrap_or_default())).await?,
        domains: domains.0.clone(),
        github: github::cached(),
        blocks: auth.blocks(Instant::now()),
        attempts: auth.events(),
        log: access_log::entries(),
        visitors: guests::records(),
    }));
    Ok(())
}



pub fn router() -> Router {

    let limiter = RateLimiter::new(
        FixedGuard::new(),
        MokaStore::new(),
        |req: &mut Request, _: &Depot| address_hash(req),
        BasicQuota::per_second(10),
    );

    Router::new()
        .push({
            Router::with_hoop(Compression::new().enable_gzip(CompressionLevel::Fastest))
                .push(Router::with_path("assets/{filename}").get(crate::routes::assets_endpoint))
                .push(Router::with_path("static/{filename}").get(crate::routes::statics_endpoint))
        })
        .push({
            Router::new()
                .push(Router::with_path("icons/{filename}").get(crate::routes::icons_endpoint))
        })
        .push({
            Router::with_hoop(limiter)
                .hoop(private)
                .push(Router::new().get(page))
                .push(Router::with_path("login").post(login))
                .push(Router::with_path("logout").post(logout))
                .push(Router::with_path("data").hoop(Compression::new().enable_gzip(CompressionLevel::Fastest)).get(data))
        })
}
