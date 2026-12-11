use crate::{Error, JsonDBDepotExt, AssetsKind};
use sawe::TemplatesDepotExt;

use sawe::salvo;
use salvo::prelude::*;






type ProjectList = Vec<Project>;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct Project {
    title: String,
    logo: Option<String>,
    info: Option<String>,
    site: String,
    desc: String,
    main: Option<bool>,
    online: Option<bool>,
    tasks: Option<Vec<ProjectTask>>
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct ProjectTask {
    name: String,
    done: Option<bool>,
    tasks: Option<Vec<ProjectTask>>
}


#[sawe::sitemap(
    name = "Projects",
    description = "An overview of p1mo's projects, showcasing ideas, creations, and development across different technologies.",
    changefreq = "weekly",
    priority = 1,
    lastmod = "2026-12-11",
)]
#[handler]
pub async fn init_default(depot: &mut Depot) -> Result<Text<String>, Error> {

    let projects = depot.find_db::<ProjectList>("projects.json").unwrap();

    let rerender = {
        projects
            .iter()
            .map(|item| {
                    if let Some(ref name) = item.logo {
                        match name.as_str() {
                            logo => {
                                return Some(Project {
                                    title: item.title.clone(),
                                    logo: Some(
                                        depot.tpl_render(
                                            AssetsKind::Logos,
                                            format!("{}.svg", logo.to_lowercase()).as_str(),
                                            &serde_json::json!({}),
                                        ).ok()?
                                    ),
                                    site: item.site.clone(),
                                    desc: item.desc.clone(),
                                    info: item.info.clone(),
                                    main: item.main,
                                    online: item.online,
                                    tasks: item.tasks.clone()
                                });
                            }
                        }
                    }
                    Some(item.clone())
            }).collect::<Vec<Option<Project>>>()
    };

    let template = depot.tpl_render(AssetsKind::Templates, "projects/base.hbs", &serde_json::json!({
        "projects": rerender
    }))?;

    Ok(Text::Html(depot.tpl_render(AssetsKind::Entrys, "index.html", &serde_json::json!({
        "content": template,
        "version": format!("v{}", env!("CARGO_PKG_VERSION")),
    }))?))
}