use serde::{Deserialize, Deserializer, Serializer};
use std::collections::BTreeMap;
use std::sync::OnceLock;



use crate::routes::references::Stats;
use crate::routes::references::Language;
use crate::routes::references::StatsView;


static STATS_HOOK: OnceLock<Box<dyn Fn(&mut Stats) + Send + Sync>> = OnceLock::new();

#[allow(unused)]
pub fn on_stats(hook: impl Fn(&mut Stats) + Send + Sync + 'static) -> bool {
    STATS_HOOK.set(Box::new(hook)).is_ok()
}

pub static VIEW_HOOK: OnceLock<Box<dyn Fn(&mut StatsView) + Send + Sync>> = OnceLock::new();

pub fn on_stats_view(hook: impl Fn(&mut StatsView) + Send + Sync + 'static) -> bool {
    VIEW_HOOK.set(Box::new(hook)).is_ok()
}




pub fn parsed_stats<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Stats, D::Error> {
    Stats::deserialize(deserializer).map(with_hook)
}

pub fn default_stats() -> Stats {
    with_hook(Stats::default())
}

pub fn with_hook(mut stats: Stats) -> Stats {
    if let Some(hook) = STATS_HOOK.get() {
        hook(&mut stats);
    }
    stats
}






pub fn languages_by_size<S: Serializer>(map: &BTreeMap<String, i64>, serializer: S) -> Result<S::Ok, S::Error> {
    let total = map.values().sum::<i64>().max(1);
    let mut list: Vec<Language> = map
        .iter()
        .map(|(name, &value)| Language { name, slug: slug(name), value, percent: (value * 100 + total / 2) / total })
        .collect();
    list.sort_by(|a, b| b.value.cmp(&a.value).then_with(|| a.name.cmp(b.name)));
    serializer.collect_seq(list)
}

/// The name the stylesheet knows a language by: `C++` is `cpp`, `Jupyter Notebook` is `jupyter-notebook`.
pub fn slug(name: &str) -> String {
    let name = name.to_lowercase().replace("++", "pp").replace('#', "sharp");
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

pub fn day_of(timestamp: &str) -> String {
    timestamp.chars().take(10).collect()
}

/// Escapes the text and turns `code` in backticks into `<code>`. An unpaired backtick stays as it is.
pub fn inline_code(text: &str) -> String {
    let escape = |part: &str| part.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let parts: Vec<&str> = text.split('`').collect();
    let paired = parts.len() % 2 == 1;
    let mut out = String::with_capacity(text.len() + 16);
    for (i, part) in parts.iter().enumerate() {
        let code = paired && i % 2 == 1;
        if i > 0 && !paired {
            out.push('`');
        }
        if code {
            out.push_str("<code>");
        }
        out.push_str(&escape(part));
        if code {
            out.push_str("</code>");
        }
    }
    out
}







