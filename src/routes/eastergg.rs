use crate::Error;

use sawe::salvo;
use salvo::prelude::*;

use crate::jsondb::JsonDBDepotExt;


#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct EasterEgg {
    icon: String,
    title: String,
    message: String,
    duration: i32,
    link: EasterLink,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct EasterLink {
    label: String,
    href: String,
}


#[handler]
pub async fn init_default(depot: &mut Depot, req: &mut Request) -> Result<Json<serde_json::Value>, Error> {

    let id = req.params().get("id").cloned().unwrap_or_default();

    let easter_egg = depot.find_db::<EasterEgg>(format!("easteregg.{}.json", id)).unwrap();

    Ok(Json(serde_json::json!(EasterEgg {
        icon: easter_egg.icon,
        title: easter_egg.title,
        message: crate::hasher::decode(&easter_egg.message).unwrap(),
        duration: easter_egg.duration,
        link: easter_egg.link
    })))

}