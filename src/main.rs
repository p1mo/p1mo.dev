mod access_log;
mod config;
mod github;
mod guests;
mod hasher;
mod routes;
mod skills;
mod logger;
mod usage;
mod visitors;

mod jsondb;
mod parker;
mod secret;
mod helpers;
mod server;
mod stats;

use std::sync::OnceLock;



use sawe::Acme;
use sawe::ReverseProxy;
pub use skills::Language;

pub use logger::Kind;

pub use jsondb::JsonDB;
pub use jsondb::JsonDBDepotExt;



use sawe::salvo;
use sawe::tokio;
use sawe::Templates;
use sawe::RouterSitemap;
use sawe::Database;

use sawe::RouterInjectExt;

use salvo::prelude::*;


static SITEMAP_XML: OnceLock<String> = OnceLock::new();



#[derive(Debug, PartialEq, Eq, Hash)]
pub enum DbKind {
    Local,
    Remote,
}

#[derive(PartialEq)]
pub enum AssetsKind {
    Icons,
    Logos,
    Assets,
    Entrys,
    Statics,
    Templates,
}






#[handler]
async fn sitemap_xml(res: &mut Response) {
    if let Some(xml) = SITEMAP_XML.get() {
        res.render(Text::Xml(xml));
    } else {
        res.status_code(
            salvo::http::StatusCode::INTERNAL_SERVER_ERROR,
        );
        res.render("Sitemap has not been initialized.");
    }
}

#[handler]
async fn robots_txt(res: &mut Response) {
    res.render(Text::Plain(include_str!("../app/www/robots.txt")));
}

















const DATABASE_FILE: &str = "temp/p1mo.db";
const DATABASE_LIMIT_MB: u64 = 1024;

#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {

    let env_level = std::env::var("P1MO_LOG_LEVEL").unwrap_or("info".to_string());

    logger::tracing_logger(&env_level).await;

    let conf = config::load_config(std::env::var("P1MO_CONFIG").unwrap_or("config.json".to_string()))?;
    let domains = stats::domains(&conf);

    let engine = {
        let templs = Templates::new_with_icons(AssetsKind::Icons, sawe::embedded_icons!());
        let mut guard = templs.write().unwrap();
        guard.add(AssetsKind::Assets, sawe::bind_dir!("temp/app/assets", root = true))?;
        guard.add(AssetsKind::Statics, sawe::bind_dir!("temp/app/static", root = true))?;
        guard.add(AssetsKind::Entrys, sawe::bind_dir!("temp/app/_entrys"))?;
        guard.add(AssetsKind::Logos, sawe::bind_dir!("app/logos"))?;
        guard.add(AssetsKind::Templates, sawe::bind_dir!("app/templates"))?;
        drop(guard);
        templs
    };

    let database = {
        let db = Database::new();
        db.open(DbKind::Local, &format!("sqlite://{DATABASE_FILE}?mode=rwc")).await?;
        helpers::apply_db_migration(db.get(&DbKind::Local).as_ref().unwrap()).await?;
        db
    };

    let db = database.clone();

    let mut acme = Acme::new();
    acme.contact(conf.acme.email)
        .cache_path(conf.acme.cache_path)
        .staging(conf.acme.staging);

    sawe::tokio::spawn(async move {

        if let Err(e) = github::run_sync(db.get(&DbKind::Local).as_ref().unwrap(), conf.github, jsondb::JsonDB::new()).await {
            tracing::error!("github sync stopped: {e}");
        }

    });

    sawe::tokio::spawn(async move {

        if cfg!(debug_assertions) {
            return;
        }

        let mut proxy = ReverseProxy::new("0.0.0.0");

        for domain in &conf.domains {
            match domain.as_slice() {
                [host, target] => {
                    proxy.add_proxy(host, target);
                },
                _ => tracing::warn!("invalid domain entry: {domain:?}"),
            }
        }

        let mut acme = acme.clone();
        for domain in proxy.domains() {
            acme.domain(domain);
        }

        let router = proxy.build().hoop(server::keep_host);

        acme.serve(std::net::SocketAddr::new(proxy.listen_ip().unwrap(), 443), router, None, None)
        .await
        .unwrap()

    });





    let monitor = usage::Monitor::new();

    monitor.clone().run()?;





    //println!("{}", hasher::encode(""));

    let park_monitor = monitor.clone();

    let mut kept = None;

    let stats_join = match (conf.stats, stats::Auth::from_env()) {
        (Some(page), Ok(auth)) => {
            let hosts = domains.0.iter().map(|domain| domain.host.to_ascii_lowercase()).collect();
            let history = stats::History::new(
                database.get(&DbKind::Local).ok_or_else(|| anyhow::anyhow!("local database missing"))?,
                hosts,
                DATABASE_FILE,
                page.database_limit_mb.unwrap_or(DATABASE_LIMIT_MB) * 1024 * 1024,
            );
            history.restore_state(&auth).await;
            history.run(monitor.clone(), auth.clone());
            history.sync_repo_traffic();
            if let Some(owners) = conf.packages {
                history.sync_packages(owners);
            }
            kept = Some((history.clone(), auth.clone()));

            let kind = ServerKind::Stats;

            let router = Router::new()
                .hoop(CatchPanic::new())
                .inject(std::sync::Arc::new(kind.clone()))
                .inject(engine.clone())
                .inject(monitor.clone())
                .inject(auth)
                .inject(history)
                .inject(domains)
                .hoop(access_log::record)
                .push(stats::router());

            Some(tokio::spawn(server::run(
                router,
                routes::init_catcher(kind, engine.clone())?,
                format!("{}:{}", page.host, page.port),
                "tls/stats",
            )))
        },
        (Some(_), Err(e)) => {
            tracing::warn!("stats page is off: {e}");
            None
        },
        (None, _) => None,
    };

    let website = tokio::spawn({

        let kind = ServerKind::Website;

        let router = {
            let mut rtr = {
                Router::new()
                    .hoop(CatchPanic::new())
                    .inject(database)
                    .inject(std::sync::Arc::new(kind.clone()))
                    .inject(engine.clone())
                    .inject(jsondb::JsonDB::new())
                    .inject(monitor)
                    .hoop(access_log::record)
                    .push(routes::router())
            };
            let sitemap = rtr.sitemap("https://p1mo.dev")?;
            tracing::debug!("sitemap: {} URLs", sitemap.len());
            SITEMAP_XML.set(sitemap.to_xml()).expect("Sitemap already initialized");
            rtr = rtr.push(Router::with_path("robots.txt").get(robots_txt));
            rtr = rtr.push(Router::with_path("sitemap.xml").get(sitemap_xml));
            rtr
        };

        server::run(
            router,
            routes::init_catcher(kind, engine.clone())?,
            format!("{}:{}", conf.host, helpers::set_public_port(conf.port)),
            "tls/web",
        )

    });

    let parker_join = match conf.parker {
        Some(park) => {
            Some(tokio::spawn({
                let kind = ServerKind::Parker;

                let router = {
                    let rtr = Router::new()
                        .hoop(CatchPanic::new())
                        .inject(std::sync::Arc::new(kind.clone()))
                        .inject(engine.clone())
                        .inject(jsondb::JsonDB::new())
                        .inject(park_monitor)
                        .hoop(access_log::record)
                        .push(parker::router());
                    rtr
                };

                server::run(
                    router,
                    routes::init_catcher(kind, engine)?,
                    format!("{}:{}", park.host, park.port),
                    "tls/park",
                )
            }))
        },
        None => None,
    };

    let (wres, pres, sres) = tokio::join!(website, optional_task(parker_join), optional_task(stats_join));

    if let Some((history, auth)) = kept {
        history.save_state(&auth).await;
    }

    tracing::info!("webserver: {:?}", wres??);
    tracing::info!("parking:   {:?}", pres?);
    tracing::info!("stats:     {:?}", sres?);

    Ok(())

}




#[derive(Debug, Clone)]
pub enum ServerKind {
    Parker,
    Website,
    Stats
}

pub type OptinalJoinHandle = Option<sawe::tokio::task::JoinHandle<Result<(), Error>>>;

pub async fn optional_task(
    task: OptinalJoinHandle,
) -> Result<Option<()>, Error> {
    match task {
        Some(handle) => Ok(Some(handle.await??)),
        None => Ok(None),
    }
}




#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Fmt(#[from] std::fmt::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    ParseIntError(#[from] std::num::ParseIntError),
    #[error(transparent)]
    VarError(#[from] std::env::VarError),
    #[error(transparent)]
    Utf8Error(#[from] std::str::Utf8Error),
    #[error(transparent)]
    FromUtf8Error(#[from] std::string::FromUtf8Error),
    #[error(transparent)]
    ParseUrlError(#[from] url::ParseError),
    #[error(transparent)]
    UfsError(#[from] sawe::ufs::Error),
    #[error(transparent)]
    Reqwest(#[from] reqwest::Error),
    #[error(transparent)]
    GlobSetError(#[from] globset::Error),
    #[error(transparent)]
    SerdeJson(#[from] serde_json::Error),
    #[error(transparent)]
    SalvoError(#[from] salvo::Error),
    #[error(transparent)]
    SaweError(#[from] sawe::Error),
    #[error(transparent)]
    SaweSQLxError(#[from] sawe::sqlx::Error),
    #[error(transparent)]
    SaweServerError(#[from] sawe::ServerError),
    #[error(transparent)]
    SaweTemplatesError(#[from] sawe::TemplatesError),
    #[error(transparent)]
    SaweHandlebarsTemplateError(#[from] sawe::handlebars::TemplateError),
    #[error(transparent)]
    SaweHandlebarsRenderError(#[from] sawe::handlebars::RenderError),
    #[error(transparent)]
    Join(#[from] tokio::task::JoinError),

    #[error("{0}")]
    Other(String),
}

#[async_trait]
impl Writer for Error {

    async fn write(mut self, _req: &mut Request, _depot: &mut Depot, res: &mut Response) {
        res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
        res.render("custom error");
    }

}
