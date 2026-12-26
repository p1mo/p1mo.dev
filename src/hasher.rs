use base64::{engine::general_purpose::STANDARD, Engine};

pub fn key(input: usize) -> u8 {
    let binding = std::env::var("P1MO_SECRET").unwrap();
    let k = binding.as_bytes();
    k[input % k.len()]
}

#[allow(unused)]
pub fn encode(input: &str) -> String {
    let encoded: Vec<u8> = input.as_bytes().iter().enumerate().map(|(i, byte)| byte ^ key(i)).collect();
    STANDARD.encode(encoded)
}

pub fn decode(input: &str) -> Result<String, String> {
    if std::env::var("P1MO_SECRET").unwrap_or_default().is_empty() {
        return Err("P1MO_SECRET is not set".to_string());
    }
    let decoded = STANDARD.decode(input).map_err(|e| e.to_string())?;
    let original: Vec<u8> = decoded.iter().enumerate().map(|(i, byte)| byte ^ key(i)).collect();
    String::from_utf8(original).map_err(|e| e.to_string())
}