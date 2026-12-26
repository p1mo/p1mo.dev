use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::{LazyLock, Mutex};

use sawe::salvo;
use salvo::http::HeaderMap;
use salvo::http::uri::{Authority, Uri};

use crate::visitors::{kind_of, Device, Kind};



const KEEP: usize = 500;
const AGENT_MAX: usize = 256;
const DOMAIN_MAX: usize = 100;
const DOMAINS_MAX: usize = 10;
const HITS_MAX: usize = 200;
const VISIT_GAP: u64 = 30 * 60;
const FORGET: u64 = 30 * 24 * 60 * 60;

const BOTS: [(&str, &str, &str); 37] = [
    ("googlebot", "Googlebot", "search"),
    ("google-inspectiontool", "Google Inspection", "search"),
    ("bingbot", "Bingbot", "search"),
    ("duckduckbot", "DuckDuckBot", "search"),
    ("applebot", "Applebot", "search"),
    ("yandex", "Yandex", "search"),
    ("baiduspider", "Baidu", "search"),
    ("gptbot", "GPTBot", "ai"),
    ("oai-searchbot", "OAI-SearchBot", "ai"),
    ("chatgpt-user", "ChatGPT", "ai"),
    ("claudebot", "ClaudeBot", "ai"),
    ("claude-user", "Claude", "ai"),
    ("perplexity", "Perplexity", "ai"),
    ("ccbot", "Common Crawl", "ai"),
    ("bytespider", "Bytespider", "ai"),
    ("amazonbot", "Amazonbot", "ai"),
    ("meta-externalagent", "Meta AI", "ai"),
    ("facebookexternalhit", "Facebook", "social"),
    ("twitterbot", "Twitter", "social"),
    ("linkedinbot", "LinkedIn", "social"),
    ("discordbot", "Discord", "social"),
    ("telegrambot", "Telegram", "social"),
    ("whatsapp", "WhatsApp", "social"),
    ("slackbot", "Slack", "social"),
    ("ahrefsbot", "Ahrefs", "seo"),
    ("semrushbot", "Semrush", "seo"),
    ("mj12bot", "Majestic", "seo"),
    ("uptimerobot", "UptimeRobot", "monitor"),
    ("lighthouse", "Lighthouse", "monitor"),
    ("censys", "Censys", "scanner"),
    ("zgrab", "zgrab", "scanner"),
    ("headless", "Headless browser", "tool"),
    ("curl/", "curl", "tool"),
    ("wget/", "Wget", "tool"),
    ("python", "Python", "tool"),
    ("go-http-client", "Go client", "tool"),
    ("scrapy", "Scrapy", "tool"),
];

const SYSTEMS: [(&str, &str); 7] = [
    ("iPad", "iPadOS"),
    ("iPhone", "iOS"),
    ("Android", "Android"),
    ("CrOS", "ChromeOS"),
    ("Windows", "Windows"),
    ("Mac OS X", "macOS"),
    ("Linux", "Linux"),
];

const BROWSERS: [(&str, &str); 8] = [
    ("Edg", "Edge"),
    ("OPR/", "Opera"),
    ("SamsungBrowser/", "Samsung Internet"),
    ("Firefox/", "Firefox"),
    ("FxiOS/", "Firefox"),
    ("CriOS/", "Chrome"),
    ("Chrome/", "Chrome"),
    ("Safari/", "Safari"),
];



#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Record {
    pub id: u64,
    pub visitor: String,
    pub kind: Cow<'static, str>,
    pub category: Cow<'static, str>,
    pub client: Cow<'static, str>,
    pub system: Cow<'static, str>,
    pub device: Cow<'static, str>,
    pub language: String,
    pub domain: String,
    pub tld: String,
    pub from: String,
    pub country: String,
    pub agent: String,
    pub site: Cow<'static, str>,
    pub path: String,
    pub domains: Vec<String>,
    pub visits: u64,
    pub requests: u64,
    pub first: u64,
    pub last: u64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Hit {
    pub at: u64,
    pub domain: String,
    pub path: String,
}

#[derive(Debug, serde::Serialize)]
pub struct Detail {
    #[serde(flatten)]
    pub record: Record,
    pub hits: Vec<Hit>,
}

pub struct Seen {
    pub client: Cow<'static, str>,
    pub bot: bool,
    pub domain: String,
}

#[derive(Default)]
struct Records {
    last: u64,
    list: HashMap<(String, String), Record>,
    hits: HashMap<u64, VecDeque<Hit>>,
}

static RECORDS: LazyLock<Mutex<Records>> = LazyLock::new(Mutex::default);



fn named<'a>(table: &[(&str, &'a str)], agent: &str) -> &'a str {
    table.iter().find(|(word, _)| agent.contains(word)).map_or("other", |(_, name)| *name)
}

fn bot_of(agent: &str) -> (&'static str, &'static str) {
    let agent = agent.to_ascii_lowercase();
    BOTS.iter().find(|(word, _, _)| agent.contains(word)).map_or(("unknown bot", "other"), |(_, name, category)| (*name, *category))
}

fn host_name(value: &str) -> String {
    value.parse::<Authority>().map_or_else(|_| String::new(), |authority| authority.host().to_ascii_lowercase().chars().take(DOMAIN_MAX).collect())
}

fn tld_of(domain: &str) -> String {
    if domain.trim_matches(['[', ']']).parse::<IpAddr>().is_ok() {
        return String::new();
    }
    domain.rsplit_once('.').map_or_else(String::new, |(_, ending)| format!(".{ending}"))
}

fn referrer_of(referrer: &str, domain: &str) -> String {
    let host = referrer.parse::<Uri>().ok().and_then(|uri| uri.authority().map(|authority| host_name(authority.as_str()))).unwrap_or_default();
    if host.trim_start_matches("www.") == domain.trim_start_matches("www.") {
        return String::new();
    }
    host
}

fn describe(visitor: &str, headers: &HeaderMap, host: &str) -> Record {
    let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let agent = header("user-agent");
    let system = named(&SYSTEMS, agent);
    let domain = host_name(host);

    let (kind, category, client, device) = match kind_of(headers) {
        Kind::Bot => {
            let (client, category) = bot_of(agent);
            ("bot", category, client, "–")
        },
        Kind::Guest(device) => ("guest", "person", named(&BROWSERS, agent), match device {
            Device::Desktop => "desktop",
            Device::Phone => "phone",
            Device::Tablet => "tablet",
        }),
    };

    Record {
        id: 0,
        visitor: visitor.to_string(),
        kind: kind.into(),
        category: category.into(),
        client: client.into(),
        system: system.into(),
        device: device.into(),
        language: header("accept-language").split([',', ';']).next().unwrap_or_default().chars().take(16).collect(),
        tld: tld_of(&domain),
        from: referrer_of(header("referer"), &domain),
        country: header("cf-ipcountry").chars().filter(char::is_ascii_alphanumeric).take(2).collect::<String>().to_ascii_uppercase(),
        domain,
        agent: agent.chars().take(AGENT_MAX).collect(),
        site: "".into(),
        path: String::new(),
        domains: Vec::new(),
        visits: 0,
        requests: 0,
        first: 0,
        last: 0,
    }
}

pub fn note(visitor: &str, headers: &HeaderMap, host: &str, site: &'static str, path: &str, at: u64) -> Seen {
    let found = describe(visitor, headers, host);
    let key = (found.visitor.clone(), found.agent.clone());
    let mut records = RECORDS.lock().unwrap_or_else(|e| e.into_inner());

    if records.list.len() >= KEEP && !records.list.contains_key(&key) {
        let oldest = records.list.iter().min_by_key(|(_, record)| (record.last, record.id)).map(|(key, _)| key.clone());
        if let Some(record) = oldest.and_then(|oldest| records.list.remove(&oldest)) {
            records.hits.remove(&record.id);
        }
    }

    let next = records.last + 1;
    let (domain, tld, from) = (found.domain.clone(), found.tld.clone(), found.from.clone());
    let record = records.list.entry(key).or_insert(Record { id: next, first: at, ..found });
    if !domain.is_empty() && !record.domains.contains(&domain) && record.domains.len() < DOMAINS_MAX {
        record.domains.push(domain.clone());
    }
    if record.requests == 0 || at.saturating_sub(record.last) > VISIT_GAP {
        record.visits += 1;
    }
    record.domain = domain.clone();
    record.tld = tld;
    if !from.is_empty() {
        record.from = from;
    }
    record.site = site.into();
    record.path = path.to_string();
    record.requests += 1;
    record.last = at;

    let (id, client, bot) = (record.id, record.client.clone(), record.kind == "bot");
    records.last = records.last.max(id);

    let hits = records.hits.entry(id).or_default();
    if hits.len() >= HITS_MAX {
        hits.pop_front();
    }
    hits.push_back(Hit { at, domain: domain.clone(), path: path.to_string() });

    Seen { client, bot, domain }
}

pub fn detail(id: u64) -> Option<Detail> {
    let records = RECORDS.lock().unwrap_or_else(|e| e.into_inner());
    let record = records.list.values().find(|record| record.id == id)?.clone();
    let hits = records.hits.get(&id).map(|hits| hits.iter().cloned().collect()).unwrap_or_default();
    Some(Detail { record, hits })
}

pub fn tablet(visitor: &str, agent: &str) {
    let agent: String = agent.chars().take(AGENT_MAX).collect();
    let mut records = RECORDS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(record) = records.list.get_mut(&(visitor.to_string(), agent)) && record.kind == "guest" {
        record.device = "tablet".into();
        if record.system == "macOS" {
            record.system = "iPadOS".into();
        }
    }
}

pub fn export() -> Vec<(Record, VecDeque<Hit>)> {
    let records = RECORDS.lock().unwrap_or_else(|e| e.into_inner());
    let mut list: Vec<(Record, VecDeque<Hit>)> = records.list.values().map(|record| (record.clone(), records.hits.get(&record.id).cloned().unwrap_or_default())).collect();
    list.sort_by_key(|(record, _)| record.id);
    list
}

pub fn import(saved: Vec<(Record, VecDeque<Hit>)>) {
    let oldest = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs().saturating_sub(FORGET));
    let mut records = RECORDS.lock().unwrap_or_else(|e| e.into_inner());
    for (record, hits) in saved.into_iter().filter(|(record, _)| record.last >= oldest) {
        records.last = records.last.max(record.id);
        records.hits.insert(record.id, hits);
        records.list.insert((record.visitor.clone(), record.agent.clone()), record);
    }
}

pub fn records() -> Vec<Record> {
    let mut list: Vec<Record> = RECORDS.lock().unwrap_or_else(|e| e.into_inner()).list.values().cloned().collect();
    list.sort_by(|a, b| b.last.cmp(&a.last).then(b.id.cmp(&a.id)));
    list
}



#[cfg(test)]
mod tests {

    use super::*;

    fn headers(agent: &str, language: &str) -> HeaderMap {
        let mut map = HeaderMap::new();
        map.insert("user-agent", agent.parse().unwrap());
        if !language.is_empty() {
            map.insert("accept-language", language.parse().unwrap());
        }
        map
    }

    #[test]
    fn names_people_and_bots() {
        let edge = describe("a", &headers("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/143.0 Safari/537.36 Edg/143.0", "de-DE,de;q=0.9"), "p1mo.dev");
        assert_eq!((&*edge.kind, &*edge.client, &*edge.system, &*edge.device, edge.language.as_str()), ("guest", "Edge", "Windows", "desktop", "de-DE"));

        let phone = describe("a", &headers("Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) Version/26.1 Mobile/15E148 Safari/604.1", "en"), "p1mo.dev");
        assert_eq!((&*phone.client, &*phone.system, &*phone.device), ("Safari", "iOS", "phone"));

        let google = describe("a", &headers("Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)", "en"), "p1mo.dev");
        assert_eq!((&*google.kind, &*google.client, &*google.category, &*google.device), ("bot", "Googlebot", "search", "–"));

        let curl = describe("a", &headers("curl/8.5.0", ""), "p1mo.dev");
        assert_eq!((&*curl.client, &*curl.category), ("curl", "tool"));
    }

    #[test]
    fn a_long_pause_is_a_new_visit() {
        let agent = headers("curl/8.5.0 (returning)", "");
        note("back", &agent, "p1mo.dev", "main", "/", 100);
        note("back", &agent, "p1mo.dev", "main", "/history", 200);
        note("back", &agent, "vemox.de", "park", "/", 200 + VISIT_GAP + 1);
        let found = records().into_iter().find(|record| record.visitor == "back").unwrap();
        assert_eq!((found.visits, found.requests), (2, 3));
        assert_eq!(found.domains, ["p1mo.dev", "vemox.de"]);
        assert_eq!(detail(found.id).unwrap().hits.len(), 3);
    }

    #[test]
    fn knows_where_a_visit_comes_from() {
        assert_eq!(referrer_of("https://www.google.com/search?q=p1mo", "p1mo.dev"), "www.google.com");
        assert_eq!(referrer_of("https://www.p1mo.dev/history", "p1mo.dev"), "");
        assert_eq!(referrer_of("not a link", "p1mo.dev"), "");
        assert_eq!(tld_of("127.0.0.1"), "");
    }

    #[test]
    fn counts_requests_of_the_same_visitor() {
        let agent = headers("Wget/1.25 (test only)", "");
        note("same", &agent, "p1mo.dev", "main", "/", 10);
        assert_eq!(note("same", &agent, "vemox.de:2223", "park", "/x", 20).client, "Wget");
        let found: Vec<Record> = records().into_iter().filter(|record| record.visitor == "same").collect();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].requests, found[0].first, found[0].last, &*found[0].site), (2, 10, 20, "park"));
        assert_eq!((found[0].domain.as_str(), found[0].tld.as_str()), ("vemox.de", ".de"));
    }

}
