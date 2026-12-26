mod catcher;
pub use catcher::init_catcher;

mod eastergg;
mod history;
mod home;
mod projects;
pub mod github;

use crate::{AssetsKind, Error, JsonDBDepotExt, Language};

use sawe::TemplatesDepotExt;

use sawe::salvo;
use salvo::prelude::*;
use salvo::writing::Redirect;
use salvo::rate_limiter::{BasicQuota, FixedGuard, MokaStore, RateLimiter};

#[sawe::sitemap(exclude)]
#[handler]
async fn references_redirect() -> Redirect {
    Redirect::permanent("/github")
}

#[handler]
pub async fn assets_endpoint(req: &mut Request, res: &mut Response, depot: &mut Depot) -> Result<(), crate::Error> {
    let file = req.uri().path().strip_prefix("/").unwrap();
    res.add_header("Content-Type", mime_guess::from_path(file).first_or_octet_stream().essence_str(), true).unwrap();
    match depot.tpl_find(AssetsKind::Assets, file) {
        Ok(data) => {
            res.write_body(data).unwrap();
        },
        Err(_) => {
            tracing::warn!("[assets] '{}' not found.", file);
            res.status_code(StatusCode::NOT_FOUND);
            res.write_body(vec![]).unwrap();
        },
    }
    Ok(())
}

#[handler]
pub async fn statics_endpoint(req: &mut Request, res: &mut Response, depot: &mut Depot) -> Result<(), crate::Error> {
    let file = req.uri().path().strip_prefix("/").unwrap();
    res.add_header("Content-Type", mime_guess::from_path(file).first_or_octet_stream().essence_str(), true).unwrap();
    match depot.tpl_find(AssetsKind::Statics, file) {
        Ok(data) => {
            res.write_body(data).unwrap();
        },
        Err(_) => {
            tracing::warn!("[static] '{}' not found.", file);
            res.status_code(StatusCode::NOT_FOUND);
            res.write_body(vec![]).unwrap();
        },
    }
    Ok(())
}

#[handler]
pub async fn icons_endpoint(req: &mut Request, res: &mut Response, depot: &mut Depot) {
    let file = req.uri().path().strip_prefix("/icons/").and_then(|name| name.strip_suffix(".svg")).unwrap_or_default();
    match depot.icons_find(AssetsKind::Icons, file) {
        Ok(data) => {
            res.add_header("Content-Type", "image/svg+xml", true).unwrap();
            res.write_body(data).unwrap();
        },
        Err(_) => {
            tracing::warn!("[icons] '{}' not found.", file);
            res.status_code(StatusCode::NOT_FOUND);
            res.write_body(vec![]).unwrap();
        },
    }
}

#[handler]
async fn skill_finder(req: &mut Request, depot: &mut Depot, res: &mut Response) -> Result<(), Error> {
    let id = req.param::<String>("id").unwrap();

    let skill_list = depot.find_db::<Vec<Language>>("skills.json").unwrap();

    res.render(
        Text::Plain(
            match skill_list.iter().find(|item| item.uiid == id) {
                Some(skill) => skill.desc.clone(),
                None => "N/A".to_string(),
            }
        )
    );

    Ok(())
}

pub fn router() -> Router {

    let limiter = RateLimiter::new(
        FixedGuard::new(),
        MokaStore::new(),
        |req: &mut Request, _: &Depot| crate::visitors::address_hash(req),
        BasicQuota::per_second(5),
    );

    Router::new()
        // ASSETS gzip Compressed
        .push({
            Router::with_hoop(Compression::new().enable_gzip(CompressionLevel::Minsize))
                .push(Router::with_path("assets/{**filename}").get(assets_endpoint))
                .push(Router::with_path("static/{**filename}").get(statics_endpoint))
        })
        // ASSETS no Compression
        .push({
            Router::new()
                .push(Router::with_path("icons/{filename}").get(icons_endpoint))
        })
        // Website Routes
        .push({
            let eid = regex::Regex::new(r"^[0-9]+$").unwrap();
            salvo::routing::PathFilter::register_wisp_regex("eid", eid);

            Router::with_hoop(limiter)
                .push(Router::with_path("online").get(crate::visitors::online))
                .push(Router::with_path("skill/{id}").get(skill_finder))
                .push(Router::with_path("easter-egg/{id:eid}").get(eastergg::init_default))
        })
        // Website Routes
        .push({
            Router::with_hoop(Compression::new().enable_gzip(CompressionLevel::Minsize))
                .hoop(crate::visitors::track)
                .push(Router::new().get(home::init_default))
                .push(Router::with_path("history").get(history::init_default))
                .push(Router::with_path("projects").get(projects::init_default))
                .push(Router::with_path("github").get(github::init_default))
                .push(Router::with_path("references").get(references_redirect))
        })
}