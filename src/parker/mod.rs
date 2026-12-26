use crate::{Error, AssetsKind};

use sawe::TemplatesDepotExt;

use sawe::salvo;
use salvo::prelude::*;
use salvo::http::uri::Authority;




#[handler]
pub async fn init_default(req: &mut Request, depot: &mut Depot) -> Result<Text<String>, Error> {

    let host = req.headers().get(salvo::http::header::HOST).and_then(|value| value.to_str().ok())
        .or_else(|| req.uri().authority().map(Authority::as_str))
        .and_then(|value| value.parse::<Authority>().ok());
    let domain = host.as_ref().map_or("", Authority::host);
    let (name, tld) = domain.split_at(domain.rfind('.').unwrap_or(domain.len()));

    Ok(Text::Html(depot.tpl_render(AssetsKind::Entrys, "domains.html", &serde_json::json!({
        "domain": domain,
        "name": name,
        "tld": tld,
        "version": format!("v{}", env!("CARGO_PKG_VERSION")),
    }))?))
}




pub fn router() -> Router {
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
        .push(Router::with_path("online").get(crate::visitors::online))
        .push(Router::with_path("{**rest}").hoop(crate::visitors::track).goal(init_default))
}