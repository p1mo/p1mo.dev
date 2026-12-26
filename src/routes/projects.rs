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

    let monitor = depot.get_typed::<crate::usage::Monitor>().unwrap();

    let projects = depot.find_db::<ProjectList>("projects.json").unwrap();

    let rerender: ProjectList = {
        projects
            .iter()
            .cloned()
            .map(|mut project| {
                project.logo = project.logo.as_deref().and_then(|name| {
                    depot
                        .tpl_render(
                            AssetsKind::Logos,
                            &format!("{}.svg", name.to_lowercase()),
                            &serde_json::json!({}),
                        )
                        .ok()
                });
                project
            })
            .collect()
    };

    let template = depot.tpl_render(AssetsKind::Templates, "projects/base.hbs", &serde_json::json!({
        "projects": rerender
    }))?;

    Ok(Text::Html(depot.tpl_render(AssetsKind::Entrys, "index.html", &serde_json::json!({
        "content": template,
        "version": format!("v{}", env!("CARGO_PKG_VERSION")),
        "online": monitor.online(),
        "uptime": &monitor.uptime_display(),
        "cpu_usage": &monitor.cpu_as_string(),
        "cpu_cores": &monitor.cores_as_string(),
        "ram_usage": &monitor.ram_as_string(),
        "perc_usage": &monitor.ram_percent_as_string(),
    }))?))
}