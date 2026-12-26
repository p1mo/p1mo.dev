use std::sync::Arc;
use std::sync::RwLock;

use crate::{AssetsKind, Error, ServerKind};

use sawe::TemplatesDepotExt;

use sawe::salvo;
use salvo::prelude::*;



#[handler]
async fn catch_all(&self, req: &Request, depot: &Depot, res: &mut Response, ctrl: &mut FlowCtrl) -> Result<Text<String>, Error> {

    let path = req.uri().path();
    let method = req.method().as_str();

    let engine = depot.get_typed::<Arc<ServerKind>>().unwrap();

    Ok(match engine.as_ref() {
        ServerKind::Stats => {

            ctrl.skip_rest();

            Text::Plain(res.status_code.and_then(|status| status.canonical_reason()).unwrap_or("error").to_string())

        },
        ServerKind::Parker => {

            ctrl.skip_rest();

            Text::Html(
                depot.tpl_render(AssetsKind::Entrys, "domains.html", &serde_json::json!({
                    "version": format!("v{}", env!("CARGO_PKG_VERSION")),
                }))?
            )

        },
        ServerKind::Website => {

            let template = depot.tpl_render(AssetsKind::Templates, "errors.hbs", &if let Some(status) = res.status_code {
                serde_json::json!({
                    "code": status.as_u16(),
                    "text": status.canonical_reason(),
                    "desc": format!("[{}] {}", method, path)
                })
            } else {
                serde_json::json!({
                    "code": "000",
                    "text": "unimplemented error",
                    "desc": format!("[{}] {}", method, path)
                })
            })?;

            ctrl.skip_rest();

            Text::Html(
                depot.tpl_render(AssetsKind::Entrys, "index.html", &serde_json::json!({
                    "content": template,
                    "version": format!("v{}", env!("CARGO_PKG_VERSION")),
                }))?
            )

        },
    })


}









pub fn init_catcher(kind: ServerKind, engine: Arc<RwLock<sawe::Templates<AssetsKind>>>) -> Result<salvo::catcher::Catcher, Error> {
    Ok(
        salvo::catcher::Catcher::default()
            .hoop(affix_state::inject(engine))
            .hoop(affix_state::inject(Arc::new(kind)))
            .hoop(crate::access_log::record_unrouted)
            .hoop(catch_all)
    )
}