use crate::{Error, AssetsKind, JsonDBDepotExt};


use sawe::TemplatesDepotExt;

use sawe::salvo;
use salvo::prelude::*;




type HistoryList = Vec<History>;

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct History {
    title: String,
    time: String,
    desc: String,
    icon: Option<String>,
    space: Option<bool>
}

#[sawe::sitemap(
    name = "History",
    description = "A personal journey through p1mo's programming beginnings, early experiences, and evolution as a developer.",
    changefreq = "weekly",
    priority = 1,
    lastmod = "2026-12-11",
)]
#[handler]
pub async fn init_default(depot: &mut Depot) -> Result<Text<String>, Error> {

    let history_list = depot.find_db::<HistoryList>("history.json").unwrap();

    let template = depot.tpl_render(AssetsKind::Templates, "history/base.hbs", &serde_json::json!({
        "history": history_list,
    }))?;

    Ok(Text::Html(depot.tpl_render(AssetsKind::Entrys, "index.html", &serde_json::json!({
        "content": template,
        "version": format!("v{}", env!("CARGO_PKG_VERSION")),
    }))?))

}