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
        .map(|(name, &value)| {
            let percent = (value * 100 + total / 2) / total;
            let percent_label = if percent == 0 && value > 0 { "<1%".to_string() } else { format!("{percent}%") };
            Language { name, slug: slug(name), value, percent, percent_label, value_label: bytes_label(value) }
        })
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

/// `950` stays, `1000` is `1K`, `2841` is `2.8K`, `12400` is `12K`, `1250000` is `1.2M`. Cut off, not rounded.
pub fn compact(value: i64) -> (i64, Option<i64>, &'static str) {
    let (unit, suffix) = match value {
        i64::MIN..=999 => return (value, None, ""),
        1_000..=999_999 => (1_000, "K"),
        1_000_000..=999_999_999 => (1_000_000, "M"),
        _ => (1_000_000_000, "B"),
    };
    let whole = value / unit;
    if whole >= 10 {
        return (whole, None, suffix);
    }
    match value % unit / (unit / 10) {
        0 => (whole, None, suffix),
        tenth => (whole, Some(tenth), suffix),
    }
}

/// The size of the code in the GitHub languages API is in bytes: `950 B`, `12.4 KB`, `120 KB`, `1.3 MB`.
pub fn bytes_label(bytes: i64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if size < 100.0 {
        format!("{size:.1} {}", UNITS[unit]).replace(".0 ", " ")
    } else {
        format!("{size:.0} {}", UNITS[unit])
    }
}

pub fn compact_text(value: i64) -> String {
    match compact(value) {
        (whole, Some(tenth), suffix) => format!("{whole}.{tenth}{suffix}"),
        (whole, None, suffix) => format!("{whole}{suffix}"),
    }
}

pub fn synced_label(last_synced_at: &str) -> String {
    match last_synced_at.get(..16) {
        Some(minute) => format!("{} UTC", minute.replace('T', " ")),
        None => last_synced_at.to_string(),
    }
}

/// Unix seconds as `2026-12-14T12:00:00Z` (civil date from days, no time library).
pub fn rfc3339_utc(seconds: u64) -> String {
    let (days, rest) = ((seconds / 86_400) as i64, seconds % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}



