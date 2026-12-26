use std::io::Write;
use std::sync::LazyLock;



const FILE: &str = "temp/p1mo.secret";
const CONTEXT: &str = "p1mo.dev 2026 visitor and session hashes";

static SECRET: LazyLock<[u8; 32]> = LazyLock::new(load);



fn random() -> [u8; 32] {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).expect("the system has no random numbers");
    bytes
}

fn create(path: &str) -> std::io::Result<[u8; 32]> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);

    let bytes = random();
    if let Some(folder) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(folder)?;
    }
    options.open(path)?.write_all(blake3::Hash::from_bytes(bytes).to_hex().as_bytes())?;
    Ok(bytes)
}

fn load() -> [u8; 32] {
    if cfg!(test) {
        return random();
    }

    if let Ok(value) = std::env::var("P1MO_SECRET") && !value.is_empty() {
        return blake3::derive_key(CONTEXT, value.as_bytes());
    }

    let stored = std::fs::read_to_string(FILE).ok().and_then(|text| blake3::Hash::from_hex(text.trim()).ok());

    match stored {
        Some(hash) => *hash.as_bytes(),
        None => create(FILE).unwrap_or_else(|e| {
            tracing::warn!("secret not stored, visitors are new after a restart: {e}");
            random()
        }),
    }
}

pub fn get() -> &'static [u8; 32] {
    &SECRET
}
