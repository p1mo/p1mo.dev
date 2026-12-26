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
pub async fn init_default(depot: &mut Depot, req: &mut Request, res: &mut Response) -> Result<(), Error> {

    let id = req.params().get("id").cloned().unwrap_or_default();

    let Some(easter_egg) = depot.find_db::<EasterEgg>(format!("easteregg.{}.json", id)) else {
        res.status_code(StatusCode::NOT_FOUND);
        return Ok(());
    };

    res.render(Json(EasterEgg {
        icon: easter_egg.icon,
        title: easter_egg.title,
        message: crate::hasher::decode(&easter_egg.message).map_err(Error::Other)?,
        duration: easter_egg.duration,
        link: easter_egg.link
    }));

    Ok(())

}