use crate::{Error, AssetsKind, JsonDBDepotExt, Language};


use sawe::TemplatesDepotExt;

use sawe::salvo;
use salvo::prelude::*;



#[sawe::sitemap(
    name = "Home",
    description = "A personal introduction to p1mo, highlighting his passion for programming, interests, and latest work.",
    changefreq = "weekly",
    priority = 1,
    lastmod = "2026-12-11",
)]
#[handler]
pub async fn init_default(depot: &mut Depot) -> Result<Text<String>, Error> {

    let skill_list = depot.find_db::<Vec<Language>>("skills.json").unwrap();

    let content = depot.tpl_render(AssetsKind::Templates, "home/base.hbs", &serde_json::json!({
        "skill_list": skill_list,
        "programmer_svg"  : depot.tpl_render(AssetsKind::Logos, "christmas_programmer.svg", &serde_json::json!({}))?,
        "langs_svg"  : depot.tpl_render(AssetsKind::Logos, "languages_wide.svg", &serde_json::json!({}))?,
    }))?;

    Ok(Text::Html(depot.tpl_render(AssetsKind::Entrys, "index.html", &serde_json::json!({
        "content": content,
        "version": format!("v{}", env!("CARGO_PKG_VERSION")),
    }))?))
}