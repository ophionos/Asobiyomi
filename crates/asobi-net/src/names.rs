//! DNS over HTTPS (RFC 8484): which address a site's name stands for, asked of a service that the user chose, past the provider's own.
//!
//! Not curl's own way: that asks again for each thread and after each minute, and can't be tested without a certificate. Here every thread uses
//! the same answers, for as long as the service says they are valid.

use crate::{Client, Error, Kind, Request};
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, TryLockError};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Debug, PartialEq)]
pub struct Names {
    /// Where the service is asked, such as `https://dns.example/dns-query`.
    pub service: String,
    /// The service's own addresses: the provider may not say them. Empty: ask the system.
    pub at: Vec<Ipv4Addr>,
}

static SERVICE: RwLock<Option<Arc<Names>>> = RwLock::new(None);
/// Counts the changes: connections from before one aren't used after it.
static CHANGES: AtomicU64 = AtomicU64::new(0);
/// Until when they are valid. By the clock on the wall, so that the time the device slept counts.
static KNOWN: Mutex<Option<HashMap<String, (SystemTime, Vec<Ipv4Addr>)>>> = Mutex::new(None);
/// One thread asks at a time, over one connection. The others mostly want the same name, and find it afterwards.
static ASKING: Mutex<Asking> = Mutex::new(Asking { client: None, failed: None });

struct Asking {
    client: Option<Client>,
    /// The service didn't answer: so that those who waited don't each find out by themselves.
    /// With the number of changes before it: another service may be better.
    failed: Option<(Instant, u64, Error)>,
}

const NOT_AGAIN_BEFORE: Duration = Duration::from_secs(5);
/// More than anyone's sites. The oldest are then asked for again.
const MOST: usize = 1000;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// For all clients from now on. `None`: the system looks up names.
pub fn look_up_names(with: Option<Names>) {
    let mut service = SERVICE.write().unwrap_or_else(PoisonError::into_inner);
    if service.as_deref() != with.as_ref() {
        *service = with.map(Arc::new);
        CHANGES.fetch_add(1, SeqCst);
        *lock(&KNOWN) = None;
    }
}

pub fn names() -> Option<Arc<Names>> {
    SERVICE.read().unwrap_or_else(PoisonError::into_inner).clone()
}

pub(crate) fn changes() -> u64 {
    CHANGES.load(SeqCst)
}

/// The name and the port in an address, if the service is the one to ask. Names at home are known only there.
fn wanted(url: &str) -> Option<(String, u16)> {
    let (scheme, rest) = url.split_once("://")?;
    let port = match scheme.to_ascii_lowercase().as_str() {
        "https" => 443,
        "http" => 80,
        _ => return None,
    };
    let place = rest.split(['/', '?', '#', '\\']).next()?;
    let place = place.rsplit_once('@').map_or(place, |(_, place)| place).to_ascii_lowercase();
    let (host, port) = match place.rsplit_once(':') {
        Some((host, number)) => (host.to_string(), number.parse().ok()?),
        None => (place, port),
    };
    let at_home = ["local", "localhost", "lan", "home", "internal", "arpa", "test"];
    let fits = host.len() <= 253
        && host.split('.').count() > 1
        && host.split('.').all(|part| (1..=63).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)))
        // The last part of an address in numbers is a number.
        && host.rsplit('.').next().is_some_and(|last| !at_home.contains(&last) && !last.bytes().all(|b| b.is_ascii_digit()));
    fits.then_some((host, port))
}

fn line(host: &str, port: u16, at: &[Ipv4Addr]) -> Option<String> {
    let all: Vec<_> = at.iter().map(Ipv4Addr::to_string).collect();
    // "+": not for ever.
    (!all.is_empty()).then(|| format!("+{host}:{port}:{}", all.join(",")))
}

/// What curl has to know before it goes to `url`. `None`: it can ask the system.
pub(crate) fn resolved(url: &str, stop: &dyn Fn(usize) -> bool) -> Result<Option<String>, Error> {
    // First: if the service changes in between, its answer isn't kept.
    let since = changes();
    let (Some(service), Some((host, port))) = (names(), wanted(url)) else { return Ok(None) };
    loop {
        if let Some((_, at)) = lock(&KNOWN).as_ref().and_then(|k| k.get(&host)).filter(|(until, _)| *until > SystemTime::now()) {
            return Ok(line(&host, port, at));
        }
        let mut asking = match ASKING.try_lock() {
            Ok(asking) => asking,
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            Err(TryLockError::WouldBlock) => {
                if stop(0) {
                    return Err(Error { kind: Kind::Cancelled, text: "stopped".into() });
                }
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
        };
        if let Some((_, _, error)) = asking.failed.as_ref().filter(|(at, then, _)| *then == since && at.elapsed() < NOT_AGAIN_BEFORE) {
            return Err(error.clone());
        }
        // Someone else may have asked while this one came to its turn.
        if lock(&KNOWN).as_ref().and_then(|k| k.get(&host)).is_some_and(|(until, _)| *until > SystemTime::now()) {
            continue;
        }
        let answer = ask(asking.client.get_or_insert_with(Client::default), &service, &host, stop);
        asking.failed = None;
        let (valid, at) = match answer {
            Ok(answer) => answer,
            Err(error) => {
                if error.kind == Kind::NameService {
                    asking.failed = Some((Instant::now(), since, error.clone()));
                }
                return Err(error);
            }
        };
        if changes() == since {
            let mut known = lock(&KNOWN);
            let known = known.get_or_insert_with(HashMap::new);
            if known.len() >= MOST {
                known.clear();
            }
            known.insert(host.clone(), (SystemTime::now() + Duration::from_secs(valid.into()), at.clone()));
        }
        return Ok(line(&host, port, &at));
    }
}

fn ask(client: &mut Client, service: &Names, host: &str, stop: &dyn Fn(usize) -> bool) -> Result<(u32, Vec<Ipv4Addr>), Error> {
    let gone = |text: String| Error { kind: Kind::NameService, text };
    let request = Request {
        method: "POST".into(),
        url: service.service.clone(),
        headers: ["Content-Type", "Accept"].map(|name| (name.into(), "application/dns-message".into())).into(),
        body: Some(question(host)),
        limit: 64 << 10,
        stay: true,
    };
    let own = wanted(&service.service).and_then(|(host, port)| line(&host, port, &service.at));
    let answer = client.again(&request, stop, own.as_deref(), true).map_err(|e| match e.kind {
        // These have nothing to do with the service.
        Kind::Cancelled | Kind::Offline | Kind::Clock => e,
        _ => gone(e.to_string()),
    })?.0;
    if answer.status != 200 {
        return Err(gone(format!("status {}", answer.status)));
    }
    match read(&answer.body) {
        Some(Answer::At(valid, at)) => Ok((valid, at)),
        Some(Answer::Nobody) => Err(Error { kind: Kind::NoSuchSite, text: "the DNS service doesn't know this name".into() }),
        None => Err(gone("an answer that makes no sense".into())),
    }
}

/// One question: the IPv4 addresses of `host`. The number is 0, as RFC 8484 wants it.
fn question(host: &str) -> Vec<u8> {
    let mut q = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for part in host.split('.') {
        q.push(part.len() as u8);
        q.extend(part.as_bytes());
    }
    q.extend([0, 0, 1, 0, 1]);
    q
}

#[derive(Debug, PartialEq)]
enum Answer {
    /// Valid for so many seconds.
    At(u32, Vec<Ipv4Addr>),
    Nobody,
}

/// `None`: damaged, or the service had a problem of its own.
fn read(m: &[u8]) -> Option<Answer> {
    let two = |at: usize| Some(u16::from_be_bytes(m.get(at..at + 2)?.try_into().ok()?));
    // The place after a name. It may end in a reference to another one.
    let after_name = |mut at: usize| loop {
        match *m.get(at)? {
            0 => return Some(at + 1),
            n if n >= 0xC0 => return Some(at + 2),
            n => at += 1 + usize::from(n),
        }
    };
    let (flags, questions, answers) = (two(2)?, two(4)?, two(6)?);
    match flags & 0xF {
        _ if flags & 0x8000 == 0 => return None,
        0 => {}
        // 2: the service reached nobody who knows, which mostly means a broken site.
        2 | 3 => return Some(Answer::Nobody),
        _ => return None,
    }
    let mut at = 12;
    for _ in 0..questions {
        at = after_name(at)? + 4;
    }
    let (mut valid, mut found) = (u32::MAX, Vec::new());
    for _ in 0..answers {
        at = after_name(at)?;
        let (kind, class) = (two(at)?, two(at + 2)?);
        let seconds = u32::from_be_bytes(m.get(at + 4..at + 8)?.try_into().ok()?);
        let data = m.get(at + 10..at + 10 + usize::from(two(at + 8)?))?;
        at += 10 + data.len();
        // Also of the other names on the way.
        valid = valid.min(seconds);
        if let (1, 1, Ok(ip)) = (kind, class, <[u8; 4]>::try_from(data)) {
            found.push(Ipv4Addr::from(ip));
        }
    }
    // Some services say 0.0.0.0 for what they block.
    found.retain(|ip| !ip.is_unspecified());
    Some(if found.is_empty() { Answer::Nobody } else { Answer::At(valid.min(24 * 60 * 60), found) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whom_to_ask() {
        let host = |url: &str| wanted(url).map(|(host, port)| format!("{host} {port}"));
        assert_eq!(host("https://Site.Example/a:b@c").unwrap(), "site.example 443");
        assert_eq!(host("http://me:secret@a-b.site.example:81?x").unwrap(), "a-b.site.example 81");
        for home in ["http://127.0.0.1:80/", "http://[::1]/", "http://nas/", "http://nas.local/", "http://a..b/", "http://é.example/", "file:///a.b", "a.b", "https://a.b:x/"] {
            assert_eq!(host(home), None, "{home}");
        }
    }

    #[test]
    fn what_a_service_says() {
        assert_eq!(question("a.bc"), b"\0\0\x01\0\0\x01\0\0\0\0\0\0\x01a\x02bc\0\0\x01\0\x01");
        // Another name first, then two addresses, one of them for no one.
        let whole = [&b"\0\0\x81\x80\0\x01\0\x03\0\0\0\0\x01a\x02bc\0\0\x01\0\x01"[..],
            b"\xC0\x0C\0\x05\0\x01\0\0\0\x1E\0\x04\x01d\xC0\x0E",
            b"\xC0\x22\0\x01\0\x01\0\0\x01\0\0\x04\x01\x02\x03\x04",
            b"\xC0\x22\0\x01\0\x01\0\0\x01\0\0\x04\0\0\0\0"].concat();
        assert_eq!(read(&whole), Some(Answer::At(30, vec![Ipv4Addr::new(1, 2, 3, 4)])));
        for end in 0..whole.len() {
            assert_eq!(read(&whole[..end]), None, "{end}");
        }
        for (flags, answer) in [(3, Some(Answer::Nobody)), (2, Some(Answer::Nobody)), (5, None)] {
            assert_eq!(read(&[0, 0, 0x81, flags, 0, 0, 0, 0, 0, 0, 0, 0]), answer);
        }
        assert_eq!(read(b"\0\0\x81\x80\0\0\0\0\0\0\0\0"), Some(Answer::Nobody));
        assert_eq!(read(b"<html>an error page</html>"), None);
    }
}
