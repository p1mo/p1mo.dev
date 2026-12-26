//! Who is on the site right now: guests with their kind of device and the site they are on, and bots.
//!
//! Everything stays in memory and is gone with the process. A visitor is a blake3 hash of address and user agent, made with a key
//! that is random on every start; the address itself is never kept, and there is no cookie.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::net::IpAddr;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use sawe::salvo;
use salvo::http::HeaderMap;
use salvo::prelude::*;

use crate::ServerKind;
use crate::usage::Monitor;



/// An open page calls every 30 seconds (stats.ts), so a guest who left is gone after two and a half missed calls at the latest.
const GUEST_STAYS: Duration = Duration::from_secs(75);

/// A bot fetches and leaves, it never calls again: it counts for a while after its last page.
const BOT_STAYS: Duration = Duration::from_secs(5 * 60);

/// A flood of invented visitors must not fill the memory.
const LIMIT: usize = 20_000;

/// Words that only bots have in their user agent, in lower case. Tools like curl need no entry, see [`is_bot`].
const BOT_WORDS: [&str; 14] = [
    "bot", "crawl", "spider", "slurp", "compatible;", "headless", "lighthouse", "facebookexternalhit",
    "mediapartners", "inspectiontool", "scanner", "python", "phantomjs", "scrapy",
];



#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Device {
    Desktop,
    Phone,
    Tablet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Site {
    Website,
    Park,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Guest(Device),
    Bot,
}

impl Kind {

    fn stays(self) -> Duration {
        match self {
            Kind::Guest(_) => GUEST_STAYS,
            Kind::Bot => BOT_STAYS,
        }
    }

}

#[derive(Debug, Clone, Copy)]
struct Visitor {
    kind: Kind,
    site: Site,
    last: Instant,
}

impl Visitor {

    fn is_here(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.last) < self.kind.stays()
    }

}

/// The numbers for the templates and for `/online`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct Online {
    pub guests: usize,
    pub desktop: usize,
    pub phone: usize,
    pub tablet: usize,
    pub bots: usize,
    pub website: usize,
    pub park: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Visitors {
    seen: Arc<Mutex<HashMap<blake3::Hash, Visitor>>>,
}

impl Visitors {

    /// Notes that somebody is here. `tablet` is what the page itself found out: an iPad calls itself a Mac.
    fn note(&self, address: Option<IpAddr>, headers: &HeaderMap, site: Site, tablet: bool, now: Instant) {
        let agent = header(headers, "user-agent");
        let id = hash_of(address, agent);

        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        if seen.len() >= LIMIT && !seen.contains_key(&id) {
            seen.retain(|_, visitor| visitor.is_here(now));
            if seen.len() >= LIMIT {
                return;
            }
        }

        match seen.entry(id) {
            Entry::Occupied(mut entry) => {
                let visitor = entry.get_mut();
                visitor.last = now;
                visitor.site = site;
                if tablet && visitor.kind != Kind::Bot {
                    visitor.kind = Kind::Guest(Device::Tablet);
                }
            },
            Entry::Vacant(entry) => {
                let kind = match kind_of(headers) {
                    Kind::Guest(_) if tablet => Kind::Guest(Device::Tablet),
                    kind => kind,
                };
                entry.insert(Visitor { kind, site, last: now });
            },
        }
    }

    fn count(&self, now: Instant) -> Online {
        let mut sum = Online::default();
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        seen.retain(|_, visitor| visitor.is_here(now));
        for visitor in seen.values() {
            match visitor.kind {
                Kind::Bot => sum.bots += 1,
                Kind::Guest(device) => {
                    sum.guests += 1;
                    match visitor.site {
                        Site::Website => sum.website += 1,
                        Site::Park => sum.park += 1,
                    }
                    match device {
                        Device::Desktop => sum.desktop += 1,
                        Device::Phone => sum.phone += 1,
                        Device::Tablet => sum.tablet += 1,
                    }
                },
            }
        }
        sum
    }

    pub fn online(&self) -> Online {
        self.count(Instant::now())
    }

}



static SECRET: LazyLock<[u8; 32]> = LazyLock::new(|| {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).expect("the system has no random numbers");
    bytes
});

fn hash_of(address: Option<IpAddr>, agent: &str) -> blake3::Hash {
    let mut hasher = blake3::Hasher::new_keyed(&SECRET);
    match address {
        Some(IpAddr::V4(ip)) => hasher.update(&ip.octets()),
        Some(IpAddr::V6(ip)) => hasher.update(&ip.octets()),
        None => hasher.update(&[]),
    };
    hasher.update(agent.as_bytes());
    hasher.finalize()
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or_default()
}

/// Bots that say so are found by their name, simple tools because every browser starts with `Mozilla/` and sends its languages.
/// A bot that imitates a browser completely looks like a guest; it only drops out sooner, because it does not call again.
fn is_bot(headers: &HeaderMap) -> bool {
    // "CUBOT" is a brand of phones
    let agent = header(headers, "user-agent").to_ascii_lowercase().replace("cubot", "");
    !agent.starts_with("mozilla/")
        || header(headers, "accept-language").is_empty()
        || BOT_WORDS.iter().any(|word| agent.contains(word))
}

pub(crate) fn kind_of(headers: &HeaderMap) -> Kind {
    if is_bot(headers) {
        return Kind::Bot;
    }
    let agent = header(headers, "user-agent");
    let has = |word: &str| agent.contains(word);
    // Android tablets are the ones without "Mobile"
    Kind::Guest(if has("iPad") || has("Tablet") || (has("Android") && !has("Mobile")) {
        Device::Tablet
    } else if has("Mobi") || has("iPhone") || header(headers, "sec-ch-ua-mobile") == "?1" {
        Device::Phone
    } else {
        Device::Desktop
    })
}

/// The servers of Cloudflare, from <https://www.cloudflare.com/ips-v4> and <https://www.cloudflare.com/ips-v6>.
const CLOUDFLARE: [&str; 22] = [
    "173.245.48.0/20", "103.21.244.0/22", "103.22.200.0/22", "103.31.4.0/22", "141.101.64.0/18",
    "108.162.192.0/18", "190.93.240.0/20", "188.114.96.0/20", "197.234.240.0/22", "198.41.128.0/17",
    "162.158.0.0/15", "104.16.0.0/13", "104.24.0.0/14", "172.64.0.0/13", "131.0.72.0/22",
    "2400:cb00::/32", "2606:4700::/32", "2803:f800::/32", "2405:b500::/32", "2405:8100::/32",
    "2a06:98c0::/29", "2c0f:f248::/32",
];

/// The same ranges as numbers: the first address, and how many bits at its end are free.
static CLOUDFLARE_RANGES: LazyLock<Vec<(IpAddr, u32)>> = LazyLock::new(|| {
    CLOUDFLARE
        .iter()
        .filter_map(|range| {
            let (start, bits) = range.split_once('/')?;
            let start: IpAddr = start.parse().ok()?;
            Some((start, if start.is_ipv4() { 32 } else { 128 } - bits.parse::<u32>().ok()?))
        })
        .collect()
});

fn is_cloudflare(ip: IpAddr) -> bool {
    CLOUDFLARE_RANGES.iter().any(|&(start, free)| match (ip, start) {
        (IpAddr::V4(ip), IpAddr::V4(start)) => ip.to_bits() >> free == start.to_bits() >> free,
        (IpAddr::V6(ip), IpAddr::V6(start)) => ip.to_bits() >> free == start.to_bits() >> free,
        _ => false,
    })
}

/// The address of the visitor. What a proxy says about it counts only if the request really comes from Cloudflare or from the
/// same network (a tunnel, nginx); everybody else could write anything into these headers.
fn address_of(remote: Option<IpAddr>, headers: &HeaderMap) -> Option<IpAddr> {
    let remote = remote.map(|ip| ip.to_canonical());
    let is_proxy = match remote {
        Some(IpAddr::V4(ip)) if ip.is_loopback() || ip.is_private() => true,
        Some(IpAddr::V6(ip)) if ip.is_loopback() || ip.is_unique_local() => true,
        Some(ip) => is_cloudflare(ip),
        None => true,
    };
    if !is_proxy {
        return remote;
    }
    let last = header(headers, "x-forwarded-for").rsplit(',').next().unwrap_or_default();
    [header(headers, "cf-connecting-ip"), header(headers, "x-real-ip"), last]
        .iter()
        .find_map(|ip| ip.trim().parse::<IpAddr>().ok())
        .map(|ip| ip.to_canonical())
        .or(remote)
}

/// The address of the visitor behind a request, also for the rate limiter: with the address of the connection all visitors who
/// come through the same server of Cloudflare would share one limit.
fn address(req: &Request) -> Option<IpAddr> {
    address_of(req.remote_addr().ip(), req.headers())
}

pub fn address_hash(req: &Request) -> Option<blake3::Hash> {
    address(req).map(|ip| hash_of(Some(ip), ""))
}

fn site_of(depot: &Depot) -> Site {
    match depot.get_typed::<Arc<ServerKind>>().map(|kind| kind.as_ref()) {
        Ok(ServerKind::Parker) => Site::Park,
        _ => Site::Website,
    }
}

fn note(req: &Request, monitor: &Monitor, site: Site, tablet: bool) {
    monitor.visitors.note(address(req), req.headers(), site, tablet, Instant::now());
}



/// Goes in front of the pages: whoever opens one is here.
#[handler]
pub async fn track(req: &mut Request, depot: &mut Depot) {
    if let Ok(monitor) = depot.get_typed::<Monitor>() {
        note(req, monitor, site_of(depot), false);
    }
}

/// The same names as in the templates, see index.html.
#[derive(serde::Serialize)]
struct Live {
    online: Online,
    uptime: String,
    cpu_usage: String,
    ram_usage: String,
    perc_usage: String,
}

/// `/online`: an open page says that it is still here and gets the current numbers.
#[handler]
pub async fn online(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let Ok(monitor) = depot.get_typed::<Monitor>() else {
        res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
        return;
    };
    let tablet = req.query::<String>("device").as_deref() == Some("tablet");
    note(req, monitor, site_of(depot), tablet);
    if tablet && let Some(visitor) = address_hash(req) {
        crate::guests::tablet(&visitor.to_hex()[..12], header(req.headers(), "user-agent"));
    }
    let _ = res.add_header("Cache-Control", "no-store", true);
    res.render(Json(Live {
        online: monitor.visitors.online(),
        uptime: monitor.uptime_display(),
        cpu_usage: monitor.cpu_as_string(),
        ram_usage: monitor.ram_as_string(),
        perc_usage: monitor.ram_percent_as_string(),
    }));
}



#[cfg(test)]
mod tests {
    use super::*;

    const CHROME: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";
    const FIREFOX: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:146.0) Gecko/20100101 Firefox/146.0";
    const MAC: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Safari/605.1.15";
    const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Mobile/15E148 Safari/604.1";
    const ANDROID: &str = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36";
    const CUBOT: &str = "Mozilla/5.0 (Linux; Android 13; CUBOT NOTE 50) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36";
    const ANDROID_TABLET: &str = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";
    const GOOGLEBOT: &str = "Mozilla/5.0 (Linux; Android 6.0.1; Nexus 5X Build/MMB29P) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)";

    fn headers(agent: &str, language: &str) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in [("user-agent", agent), ("accept-language", language)] {
            if !value.is_empty() {
                map.insert(name, value.parse().unwrap());
            }
        }
        map
    }

    fn ip(last: u8) -> Option<IpAddr> {
        Some(IpAddr::from([203, 0, 113, last]))
    }

    #[test]
    fn tells_devices_and_bots_apart() {
        for (agent, device) in [
            (CHROME, Device::Desktop), (FIREFOX, Device::Desktop), (MAC, Device::Desktop),
            (IPHONE, Device::Phone), (ANDROID, Device::Phone), (CUBOT, Device::Phone),
            (ANDROID_TABLET, Device::Tablet),
        ] {
            assert_eq!(kind_of(&headers(agent, "de-DE")), Kind::Guest(device), "{agent}");
        }
        for agent in [GOOGLEBOT, "curl/8.5.0", "WhatsApp/2.23.20.0", "Mozilla/5.0 (compatible; GPTBot/1.2; +https://openai.com/gptbot)", ""] {
            assert_eq!(kind_of(&headers(agent, "en")), Kind::Bot, "{agent}");
        }
        // a script with the name of a browser, but without languages
        assert_eq!(kind_of(&headers(CHROME, "")), Kind::Bot);
    }

    #[test]
    fn counts_everybody_once_until_they_leave() {
        let visitors = Visitors::default();
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);

        visitors.note(ip(1), &headers(CHROME, "de"), Site::Website, false, start);
        visitors.note(ip(1), &headers(CHROME, "de"), Site::Website, false, start); // a second page
        visitors.note(ip(1), &headers(IPHONE, "de"), Site::Website, false, start); // the phone in the same network
        visitors.note(ip(2), &headers(GOOGLEBOT, "en"), Site::Website, false, start);
        assert_eq!(visitors.count(start), Online { guests: 2, desktop: 1, phone: 1, tablet: 0, bots: 1, website: 2, park: 0 });

        visitors.note(ip(1), &headers(CHROME, "de"), Site::Website, false, after(60)); // only the desktop calls again
        assert_eq!(visitors.count(after(80)), Online { guests: 1, desktop: 1, phone: 0, tablet: 0, bots: 1, website: 1, park: 0 });
        assert_eq!(visitors.count(after(301)), Online::default());
        assert!(visitors.seen.lock().unwrap().is_empty());
    }

    #[test]
    fn a_guest_counts_for_the_site_of_the_last_page() {
        let visitors = Visitors::default();
        let now = Instant::now();
        visitors.note(ip(1), &headers(CHROME, "de"), Site::Park, false, now);
        visitors.note(ip(2), &headers(CHROME, "de"), Site::Park, false, now);
        visitors.note(ip(1), &headers(CHROME, "de"), Site::Website, false, now);
        let sum = visitors.count(now);
        assert_eq!((sum.guests, sum.website, sum.park), (2, 1, 1));
    }

    #[test]
    fn an_ipad_stays_a_tablet() {
        let visitors = Visitors::default();
        let now = Instant::now();
        visitors.note(ip(1), &headers(MAC, "de"), Site::Website, false, now);
        assert_eq!(visitors.count(now).desktop, 1);
        visitors.note(ip(1), &headers(MAC, "de"), Site::Website, true, now);
        visitors.note(ip(1), &headers(MAC, "de"), Site::Website, false, now); // the next page
        assert_eq!(visitors.count(now), Online { guests: 1, desktop: 0, phone: 0, tablet: 1, bots: 0, website: 1, park: 0 });
    }

    #[test]
    fn a_flood_does_not_fill_the_memory() {
        let visitors = Visitors::default();
        let now = Instant::now();
        for n in 0..LIMIT as u32 + 500 {
            visitors.note(Some(IpAddr::from(n.to_be_bytes())), &headers(CHROME, "de"), Site::Website, false, now);
        }
        assert_eq!(visitors.count(now).guests, LIMIT);
    }

    fn address_from(remote: &str, list: &[(&'static str, &str)]) -> String {
        let mut map = HeaderMap::new();
        for (name, value) in list {
            map.insert(*name, value.parse().unwrap());
        }
        address_of(remote.parse().ok(), &map).unwrap().to_string()
    }

    #[test]
    fn knows_the_servers_of_cloudflare() {
        assert_eq!(CLOUDFLARE_RANGES.len(), CLOUDFLARE.len());
        for ip in ["104.16.0.0", "104.23.255.255", "104.27.1.1", "172.71.255.255", "131.0.75.9", "2606:4700::1", "2a06:98c7:ffff::1"] {
            assert!(is_cloudflare(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["104.15.255.255", "104.28.0.0", "172.72.0.0", "131.0.76.0", "8.8.8.8", "2606:4701::1", "2a06:98c8::1"] {
            assert!(!is_cloudflare(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn believes_only_cloudflare_and_proxies_nearby() {
        let guest = [("cf-connecting-ip", "203.0.113.9"), ("x-forwarded-for", "1.2.3.4, 203.0.113.9")];
        assert_eq!(address_from("172.68.10.1", &guest), "203.0.113.9");
        assert_eq!(address_from("::ffff:172.68.10.1", &guest), "203.0.113.9");
        assert_eq!(address_from("127.0.0.1", &guest), "203.0.113.9"); // a tunnel
        assert_eq!(address_from("10.0.0.2", &guest[1..]), "203.0.113.9"); // another proxy
        assert_eq!(address_from("203.0.113.1", &guest), "203.0.113.1"); // past Cloudflare, with an invented header
        assert_eq!(address_from("172.68.10.1", &[("cf-connecting-ip", "2001:db8::7")]), "2001:db8::7");
        assert_eq!(address_from("172.68.10.1", &[]), "172.68.10.1");
    }

    /// Two guests behind the same server of Cloudflare: each has a limit of its own.
    #[test]
    fn everybody_has_a_limit_of_their_own() {
        use salvo::rate_limiter::{BasicQuota, FixedGuard, MokaStore, RateLimiter};
        use salvo::test::TestClient;

        sawe::tokio::runtime::Runtime::new().unwrap().block_on(async {
            let limiter = RateLimiter::new(FixedGuard::new(), MokaStore::new(), |req: &mut Request, _: &Depot| address_hash(req), BasicQuota::per_minute(2));
            let service = Service::new(Router::with_hoop(limiter).push(Router::with_path("page").get(a_page)));
            let mut codes = Vec::new();
            for guest in ["203.0.113.1", "203.0.113.1", "203.0.113.1", "203.0.113.2"] {
                let res = TestClient::get("http://127.0.0.1:2222/page").add_header("cf-connecting-ip", guest, true).send(&service).await;
                codes.push(res.status_code.map(|code| code.as_u16()));
            }
            assert_eq!(codes, [Some(200), Some(200), Some(429), Some(200)]);
        });
    }

    async fn ask(service: &Service, path: &str, agent: &str, language: &str) -> serde_json::Value {
        use salvo::test::{ResponseExt, TestClient};
        let mut res = TestClient::get(format!("http://127.0.0.1:2222{path}"))
            .add_header("user-agent", agent, true)
            .add_header("accept-language", language, true)
            .send(service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::OK), "{path}");
        res.take_json().await.unwrap_or_default()
    }

    #[handler]
    async fn a_page() -> &'static str {
        "page"
    }

    /// Pages, then `/online`, through a real router.
    #[test]
    fn answers_with_the_current_numbers() {
        sawe::tokio::runtime::Runtime::new().unwrap().block_on(pages_and_numbers());
    }

    async fn pages_and_numbers() {
        let service = Service::new(
            Router::new()
                .hoop(affix_state::inject(Monitor::new()))
                .push(Router::with_path("online").get(online))
                .push(Router::with_hoop(track).push(Router::with_path("page").get(a_page))),
        );
        ask(&service, "/page", IPHONE, "de").await;
        ask(&service, "/page", GOOGLEBOT, "en").await;
        let live = ask(&service, "/online", CHROME, "de").await;
        assert_eq!(live["online"], serde_json::json!({ "guests": 2, "desktop": 1, "phone": 1, "tablet": 0, "bots": 1, "website": 2, "park": 0 }));
        for name in ["uptime", "cpu_usage", "ram_usage", "perc_usage"] {
            assert!(live[name].is_string(), "{name}");
        }
        let live = ask(&service, "/online?device=tablet", CHROME, "de").await;
        assert_eq!(live["online"]["tablet"], 1);
    }
}
