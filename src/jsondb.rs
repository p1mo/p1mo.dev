use std::sync::Arc;

use sawe::Directory;







pub type ArcJsonDB = Arc<JsonDB>;


pub struct JsonDB {
    inner: Directory,
}


impl JsonDB {
    
    pub fn new() -> ArcJsonDB {
        Arc::new(Self { inner: sawe::embed_dir!("database") })
    }

    pub fn find<S>(&self, path: impl AsRef<std::path::Path>) -> Option<S>
    where 
        S: serde::de::DeserializeOwned,
    {
        for entry in self.inner.iter() {
            if entry.path.ends_with(path.as_ref()) {
                return Some(serde_json::from_slice(&entry.bytes().ok()?.unwrap()).ok()?)
            }
        }
        None
    }

}




pub trait JsonDBDepotExt {
    
    fn find_db<S>(&self, path: impl AsRef<std::path::Path>) -> Option<S>
    where
        S: serde::de::DeserializeOwned;
    
}

impl JsonDBDepotExt for sawe::salvo::Depot {

    fn find_db<S>(&self, path: impl AsRef<std::path::Path>) -> Option<S>
    where
        S: serde::de::DeserializeOwned
    {
        let engine = self.get_typed::<ArcJsonDB>().unwrap();
        engine.find(path)
    }

}
