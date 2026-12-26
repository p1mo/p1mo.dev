use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::Error;



pub const KEY_MIN: usize = 32;
pub const SESSION: Duration = Duration::from_secs(12 * 60 * 60);

const ATTEMPTS: u32 = 5;
const WINDOW: Duration = Duration::from_secs(15 * 60);
const BLOCK: Duration = Duration::from_secs(60 * 60);
const LIMIT: usize = 20_000;
const EVENTS: usize = 200;



#[derive(Debug, PartialEq, Eq)]
pub enum Check {
    Granted,
    Denied(u32),
    Blocked(Duration),
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Event {
    pub id: u64,
    pub at: u64,
    pub visitor: String,
    pub result: Cow<'static, str>,
    pub count: u64,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Saved {
    events: Events,
    attempts: Vec<(String, u32, u64, Option<u64>)>,
    sessions: Vec<(String, u64)>,
}

#[derive(Debug, serde::Serialize)]
pub struct Block {
    pub visitor: String,
    pub failures: u32,
    pub seconds: u64,
}

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
struct Events {
    last: u64,
    list: VecDeque<Event>,
}

#[derive(Debug, Clone, Copy)]
struct Attempt {
    failures: u32,
    since: Instant,
    blocked: Option<Instant>,
}

impl Attempt {

    fn is_over(&self, now: Instant) -> bool {
        match self.blocked {
            Some(until) => now >= until,
            None => now.saturating_duration_since(self.since) >= WINDOW,
        }
    }

}

struct Inner {
    secret: [u8; 32],
    key: blake3::Hash,
    attempts: Mutex<HashMap<blake3::Hash, Attempt>>,
    sessions: Mutex<HashMap<blake3::Hash, Instant>>,
    events: Mutex<Events>,
}

#[derive(Clone)]
pub struct Auth {
    inner: Arc<Inner>,
}

impl Auth {

    pub fn from_env() -> Result<Self, Error> {
        let key = std::env::var("P1MO_STATS_KEY").map_err(|_| Error::Other("P1MO_STATS_KEY is not set".to_string()))?;
        Self::new(&key)
    }

    pub fn new(key: &str) -> Result<Self, Error> {
        if key.len() < KEY_MIN {
            return Err(Error::Other(format!("P1MO_STATS_KEY needs at least {KEY_MIN} characters")));
        }
        let secret = *blake3::keyed_hash(crate::secret::get(), key.as_bytes()).as_bytes();
        Ok(Self {
            inner: Arc::new(Inner {
                secret,
                key: blake3::keyed_hash(&secret, key.as_bytes()),
                attempts: Mutex::default(),
                sessions: Mutex::default(),
                events: Mutex::default(),
            }),
        })
    }

    fn hash(&self, value: &str) -> blake3::Hash {
        blake3::keyed_hash(&self.inner.secret, value.as_bytes())
    }

    pub fn blocked(&self, visitor: blake3::Hash, now: Instant) -> Option<Duration> {
        let attempts = self.inner.attempts.lock().unwrap_or_else(|e| e.into_inner());
        let until = attempts.get(&visitor)?.blocked?;
        (until > now).then(|| until - now)
    }

    pub fn check(&self, visitor: blake3::Hash, key: &str, now: Instant) -> Check {
        let check = self.judge(visitor, key, now);
        self.remember(visitor, match check {
            Check::Granted => "signed in",
            Check::Denied(_) => "wrong key",
            Check::Blocked(_) => "blocked",
        });
        check
    }

    fn remember(&self, visitor: blake3::Hash, result: &'static str) {
        let visitor = visitor.to_hex()[..12].to_string();
        let at = unix_now();
        let mut events = self.inner.events.lock().unwrap_or_else(|e| e.into_inner());

        if let Some(event) = events.list.back_mut().filter(|event| event.visitor == visitor && event.result == result) {
            event.at = at;
            event.count += 1;
            return;
        }

        events.last += 1;
        let id = events.last;
        if events.list.len() >= EVENTS {
            events.list.pop_front();
        }
        events.list.push_back(Event { id, at, visitor, result: result.into(), count: 1 });
    }

    pub fn export(&self) -> Saved {
        let (now, unix) = (Instant::now(), unix_now());
        let ahead = |until: Instant| unix + until.saturating_duration_since(now).as_secs();

        let mut attempts: Vec<(String, u32, u64, Option<u64>)> = self.inner.attempts.lock().unwrap_or_else(|e| e.into_inner()).iter()
            .filter(|(_, attempt)| !attempt.is_over(now))
            .map(|(visitor, attempt)| (visitor.to_hex().to_string(), attempt.failures, unix.saturating_sub(now.saturating_duration_since(attempt.since).as_secs()), attempt.blocked.map(ahead)))
            .collect();
        attempts.sort();

        let mut sessions: Vec<(String, u64)> = self.inner.sessions.lock().unwrap_or_else(|e| e.into_inner()).iter()
            .filter(|(_, until)| **until > now)
            .map(|(token, until)| (token.to_hex().to_string(), ahead(*until)))
            .collect();
        sessions.sort();

        Saved { events: self.inner.events.lock().unwrap_or_else(|e| e.into_inner()).clone(), attempts, sessions }
    }

    pub fn import(&self, saved: Saved) {
        let (now, unix) = (Instant::now(), unix_now());
        let ahead = |until: u64| now + Duration::from_secs(until.saturating_sub(unix));

        let mut attempts = self.inner.attempts.lock().unwrap_or_else(|e| e.into_inner());
        for (visitor, failures, since, blocked) in saved.attempts {
            let Ok(visitor) = blake3::Hash::from_hex(&visitor) else {
                continue;
            };
            let since = now.checked_sub(Duration::from_secs(unix.saturating_sub(since))).unwrap_or(now);
            attempts.insert(visitor, Attempt { failures, since, blocked: blocked.map(ahead) });
        }

        let mut sessions = self.inner.sessions.lock().unwrap_or_else(|e| e.into_inner());
        for (token, until) in saved.sessions {
            if let Ok(token) = blake3::Hash::from_hex(&token) && until > unix {
                sessions.insert(token, ahead(until));
            }
        }

        *self.inner.events.lock().unwrap_or_else(|e| e.into_inner()) = saved.events;
    }

    pub fn events(&self) -> Vec<Event> {
        self.inner.events.lock().unwrap_or_else(|e| e.into_inner()).list.iter().rev().cloned().collect()
    }

    pub fn blocks(&self, now: Instant) -> Vec<Block> {
        let attempts = self.inner.attempts.lock().unwrap_or_else(|e| e.into_inner());
        attempts.iter().filter_map(|(visitor, attempt)| {
            let until = attempt.blocked.filter(|until| *until > now)?;
            Some(Block { visitor: visitor.to_hex()[..12].to_string(), failures: attempt.failures, seconds: (until - now).as_secs() })
        }).collect()
    }

    fn judge(&self, visitor: blake3::Hash, key: &str, now: Instant) -> Check {
        let mut attempts = self.inner.attempts.lock().unwrap_or_else(|e| e.into_inner());

        if attempts.len() >= LIMIT {
            attempts.retain(|_, attempt| !attempt.is_over(now));
            if attempts.len() >= LIMIT {
                attempts.retain(|_, attempt| attempt.blocked.is_some());
            }
        }

        if let Some(until) = attempts.get(&visitor).and_then(|attempt| attempt.blocked).filter(|until| *until > now) {
            return Check::Blocked(until - now);
        }

        if self.hash(key) == self.inner.key {
            attempts.remove(&visitor);
            return Check::Granted;
        }

        let fresh = Attempt { failures: 0, since: now, blocked: None };
        let attempt = attempts.entry(visitor).or_insert(fresh);
        if attempt.is_over(now) {
            *attempt = fresh;
        }
        attempt.failures += 1;

        if attempt.failures >= ATTEMPTS {
            attempt.blocked = Some(now + BLOCK);
            tracing::warn!("stats: visitor {} blocked after {ATTEMPTS} wrong keys", &visitor.to_hex()[..12]);
            return Check::Blocked(BLOCK);
        }

        Check::Denied(ATTEMPTS - attempt.failures)
    }

    pub fn open_session(&self, now: Instant) -> Result<String, Error> {
        let token = blake3::Hash::from_bytes(random()?).to_hex().to_string();
        let mut sessions = self.inner.sessions.lock().unwrap_or_else(|e| e.into_inner());
        sessions.retain(|_, until| *until > now);
        sessions.insert(self.hash(&token), now + SESSION);
        Ok(token)
    }

    pub fn has_session(&self, token: &str, now: Instant) -> bool {
        let sessions = self.inner.sessions.lock().unwrap_or_else(|e| e.into_inner());
        sessions.get(&self.hash(token)).is_some_and(|until| *until > now)
    }

    pub fn close_session(&self, token: &str) {
        self.inner.sessions.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.hash(token));
    }

}



fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

pub fn random() -> Result<[u8; 32], Error> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|e| Error::Other(e.to_string()))?;
    Ok(bytes)
}



#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "0123456789abcdef0123456789abcdef";

    fn visitor(name: &str) -> blake3::Hash {
        blake3::hash(name.as_bytes())
    }

    #[test]
    fn refuses_a_short_key() {
        assert!(Auth::new("short").is_err());
        assert!(Auth::new(KEY).is_ok());
    }

    #[test]
    fn blocks_after_too_many_wrong_keys() {
        let auth = Auth::new(KEY).unwrap();
        let now = Instant::now();
        for left in (1..ATTEMPTS).rev() {
            assert_eq!(auth.check(visitor("a"), "wrong", now), Check::Denied(left));
        }
        assert_eq!(auth.check(visitor("a"), "wrong", now), Check::Blocked(BLOCK));
        assert_eq!(auth.check(visitor("a"), KEY, now), Check::Blocked(BLOCK));
        assert_eq!(auth.check(visitor("b"), KEY, now), Check::Granted);
        assert_eq!(auth.check(visitor("a"), KEY, now + BLOCK), Check::Granted);
    }

    #[test]
    fn forgets_old_failures() {
        let auth = Auth::new(KEY).unwrap();
        let now = Instant::now();
        assert_eq!(auth.check(visitor("a"), "wrong", now), Check::Denied(ATTEMPTS - 1));
        assert_eq!(auth.check(visitor("a"), "wrong", now + WINDOW), Check::Denied(ATTEMPTS - 1));
    }

    #[test]
    fn remembers_attempts_and_blocks() {
        let auth = Auth::new(KEY).unwrap();
        let now = Instant::now();
        for _ in 0..ATTEMPTS + 2 {
            auth.check(visitor("a"), "wrong", now);
        }
        let events: Vec<(String, u64)> = auth.events().iter().map(|event| (event.result.to_string(), event.count)).collect();
        assert_eq!(events, [("blocked".to_string(), 3), ("wrong key".to_string(), 4)]);
        assert_eq!(auth.blocks(now).len(), 1);
        assert!(auth.blocks(now + BLOCK).is_empty());
    }

    #[test]
    fn keeps_blocks_and_sessions_over_a_restart() {
        let auth = Auth::new(KEY).unwrap();
        let now = Instant::now();
        let token = auth.open_session(now).unwrap();
        for _ in 0..ATTEMPTS {
            auth.check(visitor("a"), "wrong", now);
        }
        let saved = serde_json::to_string(&auth.export()).unwrap();

        let next = Auth::new(KEY).unwrap();
        next.import(serde_json::from_str(&saved).unwrap());
        assert!(next.has_session(&token, Instant::now()));
        assert!(next.blocked(visitor("a"), Instant::now()).is_some());
        assert_eq!(next.events().len(), auth.events().len());
    }

    #[test]
    fn sessions_end() {
        let auth = Auth::new(KEY).unwrap();
        let now = Instant::now();
        let token = auth.open_session(now).unwrap();
        assert!(auth.has_session(&token, now));
        assert!(!auth.has_session(&token, now + SESSION));
        assert!(!auth.has_session("invented", now));
        auth.close_session(&token);
        assert!(!auth.has_session(&token, now));
    }
}
