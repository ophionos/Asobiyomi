//! Tracking: what someone reads here goes into their list at a service such as AniList (docs/specs/tracking.md).
//!
//! | Request | Events |
//! |---|---|
//! | `trackers` | `trackers`: a list of `service`, `name`, `user` (null: not logged in), `ended`: the service no longer accepts the login, `waiting`: how many manga it wasn't told about yet, `password`: it wants a name and a password, `rereads`: it knows that status |
//! | `track_login` with `service`, and `token`: for a service that shows one; or `user` and `password` | `done` with `user` |
//! | `track_door` with `service` and `words` (`title`, `open`, `paste`, `button`, `sent`): a page for a phone in the same Wi-Fi, until someone has logged in there or this is cancelled | `part` with `address`, to be typed on the phone; `part` with `error` for each login that is no good; `done` with `user` |
//! | `track_logout` with `service`: the links stay | `done` |
//! | `track_find` with `service`, `query` | `found`: a list of `id`, `title`, `cover`, `kind`, `year`, `chapters` (0: nobody knows) |
//! | `tracks` with `manga`, perhaps `refresh`: ask the services | `tracks`: a list of `service`, `name`, `title`, `url`, `total`, `status`, `read`, `score` (of 100), `waiting`; `started` and `finished`, days like `2026-12-31`, or null, both missing where the service has none; `undated`: it lets a day be taken back; `private`, missing where the service has no such thing |
//! | `track` with `manga`, `service`, `id`: links them. What was read more, here or there, counts | `tracks` |
//! | `track_set` with `manga`, `service` and `status`, `read`, `score`, `started`, `finished` (a day, or null to remove it) or `private` | `tracks` |
//! | `untrack` with `manga`, `service`, perhaps `there`: takes it out of the list at the service too | `tracks` |
//!
//! By itself: `tracked` with `manga` when a service was told.
//!
//! A `status` is `reading`, `completed`, `on_hold`, `dropped`, `planned` or `rereading`.
//! Errors of their own: `bad_days` (finished before it was started), `not_logged_in`, `login_ended`, `no_wifi`, `no_door`.

mod accounts;
mod anilist;
mod mangaupdates;
mod myanimelist;

pub(crate) use accounts::ACCOUNTS;
use accounts::Accounts;

use crate::app::App;
use crate::backup::Link;
use crate::door::Door;
use crate::limits::{TRACKING_BUSY, TRACKING_SPACE, TRACKING_WAIT};
use crate::network::Stop;
use crate::{log, Fail, Reply};
use asobi_db::{now_ms, Pending, Track};
use asobi_engine::{Host, HttpRequest};
use serde_json::{json, Value};
use std::hash::{BuildHasher, Hasher};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Service {
    AniList,
    MyAnimeList,
    MangaUpdates,
}

const SERVICES: [Service; 3] = [Service::AniList, Service::MyAnimeList, Service::MangaUpdates];
const STATUSES: [&str; 6] = ["reading", "completed", "on_hold", "dropped", "planned", "rereading"];
const READING: i64 = 1;
const COMPLETED: i64 = 2;
const ON_HOLD: i64 = 3;
const DROPPED: i64 = 4;
const PLANNED: i64 = 5;
const REREADING: i64 = 6;

/// A manga as a service lists it.
struct Found {
    id: i64,
    title: String,
    cover: String,
    kind: String,
    year: i64,
    /// 0: nobody knows yet.
    chapters: i64,
    url: String,
}

/// What the user's list says about a manga.
#[derive(Clone, Debug)]
struct Entry {
    id: i64,
    status: i64,
    read: f64,
    score: i64,
    started_at: i64,
    finished_at: i64,
    private: bool,
}

impl Service {
    fn named(name: &Value) -> Result<Service, Fail> {
        SERVICES.into_iter().find(|s| *name == s.key()).ok_or_else(|| Fail::new("bad_request"))
    }
    /// For requests, and for the file with the accounts.
    fn key(self) -> &'static str {
        match self {
            Service::AniList => "anilist",
            Service::MyAnimeList => "myanimelist",
            Service::MangaUpdates => "mangaupdates",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Service::AniList => "AniList",
            Service::MyAnimeList => "MyAnimeList",
            Service::MangaUpdates => "MangaUpdates",
        }
    }
    /// The page where someone allows this app to change their list. The number in it says which app asks; it is no secret.
    /// `None`: it wants a name and a password. They are typed here, because the way from a phone to the console can be read by others.
    fn login(self, secret: &str) -> Option<String> {
        match self {
            // Afterwards AniList shows the token, to be copied.
            Service::AniList => Some("https://anilist.co/api/v2/oauth/authorize?client_id=62523&response_type=token".into()),
            Service::MyAnimeList => Some(myanimelist::login(secret)),
            Service::MangaUpdates => None,
        }
    }
    /// What the file with the accounts needs, from what someone pasted, or from their name and password (`secret`).
    fn enter(self, http: &mut Ask, pasted: &str, secret: &str) -> Result<Value, Fail> {
        match self {
            Service::AniList => Ok(json!({ "token": value_in(pasted, "access_token") })),
            Service::MyAnimeList => myanimelist::enter(http, &value_in(pasted, "code"), secret),
            Service::MangaUpdates => mangaupdates::enter(http, pasted, secret),
        }
    }
    fn renew(self, http: &mut Ask, refresh: &str) -> Result<Value, Fail> {
        match self {
            // It can't be renewed.
            Service::AniList | Service::MangaUpdates => Err(Fail::new("login_ended")),
            Service::MyAnimeList => myanimelist::renew(http, refresh),
        }
    }
    /// Whether its list says when someone started and finished.
    fn has_dates(self) -> bool {
        match self {
            Service::AniList | Service::MyAnimeList => true,
            Service::MangaUpdates => false,
        }
    }
    /// Whether others can be kept from seeing an entry.
    fn has_private(self) -> bool {
        match self {
            Service::AniList => true,
            Service::MyAnimeList | Service::MangaUpdates => false,
        }
    }
    /// Whether a day can be taken back. MyAnimeList doesn't say how, and Mihon can't either.
    fn can_undate(self) -> bool {
        match self {
            Service::AniList => true,
            Service::MyAnimeList | Service::MangaUpdates => false,
        }
    }
    /// In the library: Mihon's number.
    fn number(self) -> i64 {
        match self {
            Service::AniList => 2,
            Service::MyAnimeList => 1,
            Service::MangaUpdates => 7,
        }
    }
    /// Whether it knows "reading again".
    fn rereads(self) -> bool {
        self != Service::MangaUpdates
    }
    /// Mihon's numbers for our statuses, in the order of ours. They are AniList's.
    fn in_backup(self) -> [i64; 6] {
        match self {
            Service::AniList => [1, 2, 3, 4, 5, 6],
            Service::MyAnimeList => [1, 2, 3, 4, 6, 7],
            // Its lists. It doesn't know "reading again".
            Service::MangaUpdates => [0, 2, 4, 3, 1, 0],
        }
    }
    fn user(self, http: &mut Ask) -> Result<String, Fail> {
        match self {
            Service::AniList => anilist::user(http),
            Service::MyAnimeList => myanimelist::user(http),
            Service::MangaUpdates => mangaupdates::user(http),
        }
    }
    fn find(self, http: &mut Ask, words: &str) -> Result<Vec<Found>, Fail> {
        match self {
            Service::AniList => anilist::find(http, words),
            Service::MyAnimeList => myanimelist::find(http, words),
            Service::MangaUpdates => mangaupdates::find(http, words),
        }
    }
    fn entry(self, http: &mut Ask, id: i64) -> Result<(Found, Option<Entry>), Fail> {
        match self {
            Service::AniList => anilist::entry(http, id),
            Service::MyAnimeList => myanimelist::entry(http, id),
            Service::MangaUpdates => mangaupdates::entry(http, id),
        }
    }
    fn save(self, http: &mut Ask, id: i64, e: &Entry) -> Result<i64, Fail> {
        match self {
            Service::AniList => anilist::save(http, id, e),
            Service::MyAnimeList => myanimelist::save(http, id, e),
            Service::MangaUpdates => mangaupdates::save(http, id, e),
        }
    }
    /// Takes the entry with this number out of the list.
    fn remove(self, http: &mut Ask, entry: i64) -> Result<(), Fail> {
        match self {
            Service::AniList => anilist::remove(http, entry),
            Service::MyAnimeList => myanimelist::remove(http, entry),
            Service::MangaUpdates => mangaupdates::remove(http, entry),
        }
    }
}

const AGENT: &str = concat!("Asobiyomi/", env!("CARGO_PKG_VERSION"));

/// The way to a service, for one user.
struct Ask<'a> {
    host: &'a mut dyn Host,
    token: String,
    /// Where a login that has ended is renewed. Not while someone logs in.
    renew: Option<(Service, Accounts)>,
}

impl Ask<'_> {
    fn new<'a>(host: &'a mut dyn Host, service: Service, accounts: &Accounts) -> Result<Ask<'a>, Fail> {
        Ok(Ask { host, token: accounts.token(service)?, renew: Some((service, accounts.clone())) })
    }

    /// The same way without a login.
    fn stranger<'a>(host: &'a mut dyn Host) -> Ask<'a> {
        Ask { host, token: String::new(), renew: None }
    }

    fn json(&mut self, method: &str, address: &str, kind: &str, body: Option<String>) -> Result<Value, Fail> {
        self.renewed(false)?;
        match self.once(method, address, kind, body.clone()) {
            Err(fail) if fail.code == "login_ended" && self.renew.is_some() => {
                self.renewed(true)?;
                self.once(method, address, kind, body)
            }
            answer => answer,
        }
    }

    fn renewed(&mut self, refused: bool) -> Result<(), Fail> {
        if let Some((service, accounts)) = &self.renew {
            let renew = |refresh: &str| service.renew(&mut Ask::stranger(&mut *self.host), refresh);
            self.token = accounts.renewed(*service, &self.token, refused, renew)?;
        }
        Ok(())
    }

    fn once(&mut self, method: &str, address: &str, kind: &str, body: Option<String>) -> Result<Value, Fail> {
        let mut headers = vec![
            ("Accept".into(), "application/json".into()),
            ("Content-Type".into(), kind.into()),
            ("User-Agent".into(), if address.starts_with(mangaupdates::API) { mangaupdates::AGENT } else { AGENT }.into()),
        ];
        if !self.token.is_empty() {
            headers.push(("Authorization".into(), format!("Bearer {}", self.token)));
        }
        let request = HttpRequest { method: method.into(), url: address.into(), headers, body: body.map(String::into_bytes), follow: false };
        let answer = self.host.http(&request).map_err(|e| {
            let (code, detail) = e.split_once(": ").unwrap_or(("connection", &e));
            Fail { code: code.into(), detail: detail.into() }
        })?;
        let content: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
        // AniList answers 400 with these words to a token that it doesn't know.
        let unknown = answer.status == 400 && content["errors"][0]["message"].as_str().is_some_and(|m| m.eq_ignore_ascii_case("invalid token"));
        match answer.status {
            200..=299 => Ok(content),
            401 => Err(Fail::new("login_ended")),
            _ if unknown => Err(Fail::new("login_ended")),
            404 => Err(Fail::new("not_found")),
            status => Err(Fail { code: "http".into(), detail: status.to_string() }),
        }
    }
}

/// The login in what someone copied: the login alone, or the address of the page that they were sent to.
fn value_in(text: &str, name: &str) -> String {
    let text: String = text.split_whitespace().collect();
    let found = text.split(['?', '#', '&']).find_map(|part| part.strip_prefix(name)?.strip_prefix('='));
    found.unwrap_or(&text).into()
}

fn whole(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(0)
}

const DAY: i64 = 24 * 60 * 60 * 1000;

/// Year, month and day of a time (the days between, counted in years that begin in March).
fn day(ms: i64) -> (i64, i64, i64) {
    let days = ms.div_euclid(DAY) + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let (d, m) = (of_year - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    (year + era * 400 + i64::from(m <= 2), m, d)
}

pub(crate) const KNOWN_SERVICES: [i64; 3] = [1, 2, 7];

pub(crate) fn from_backup(l: &Link) -> Option<Track> {
    let service = SERVICES.into_iter().find(|s| s.number() == l.service)?;
    let status = service.in_backup().iter().position(|n| *n == l.status).map_or(READING, |i| i as i64 + 1);
    // Mihon has AniList's of 100, and the others of 10.
    let score = if service == Service::AniList { l.score } else { l.score * 10.0 };
    Some(Track {
        manga: 0,
        service: l.service,
        remote: l.id,
        entry: l.entry,
        title: l.title.clone(),
        url: l.url.clone(),
        total: l.total.max(0),
        status,
        read: l.read.max(0.0),
        score: (score.round() as i64).clamp(0, 100),
        started_at: l.started_at.max(0),
        finished_at: l.finished_at.max(0),
        private: l.private,
        pending: Pending::Nothing,
    })
}

pub(crate) fn to_backup(t: &Track) -> Option<Link> {
    let service = SERVICES.into_iter().find(|s| s.number() == t.service)?;
    Some(Link {
        service: t.service,
        entry: t.entry,
        id: t.remote,
        url: t.url.clone(),
        title: t.title.clone(),
        read: t.read,
        total: t.total,
        score: match service {
            Service::AniList => t.score as f64,
            Service::MyAnimeList => ((t.score + 5) / 10) as f64,
            Service::MangaUpdates => t.score as f64 / 10.0,
        },
        status: service.in_backup()[(t.status.clamp(1, 6) - 1) as usize],
        started_at: t.started_at,
        finished_at: t.finished_at,
        private: t.private,
    })
}

/// "2026-12-31" for a time.
fn day_text(ms: i64) -> Option<String> {
    let (year, month, day) = day(ms);
    (ms != 0).then(|| format!("{year:04}-{month:02}-{day:02}"))
}

/// The time for such a text, and 0 for null. `None`: it is no day that exists.
fn time_of(day: &Value) -> Option<i64> {
    let Some(text) = day.as_str() else { return day.is_null().then_some(0) };
    let parts: Vec<i64> = text.split('-').map_while(|p| p.parse().ok()).collect();
    let [year, month, day] = parts[..] else { return None };
    let ms = (1..=12).contains(&month).then(|| from_day(year, month, day))?;
    (day_text(ms).as_deref() == Some(text)).then_some(ms)
}

/// The start of a day, as a time.
fn from_day(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
    let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    (era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468) * DAY
}

pub(crate) struct Tracking {
    accounts: Accounts,
    /// One is told at a time.
    sending: bool,
    /// Set when the app closes.
    pub stop: Stop,
    /// Not before this.
    until: Option<Instant>,
    /// The page for a phone. One at a time.
    door: Option<Door>,
}

impl Tracking {
    pub fn new(dir: &Path) -> Tracking {
        Tracking { accounts: Accounts::new(dir), sending: false, stop: Stop::default(), until: None, door: None }
    }
}

fn entry_of(t: &Track) -> Entry {
    Entry { id: t.entry, status: t.status, read: t.read, score: t.score, started_at: t.started_at, finished_at: t.finished_at, private: t.private }
}

/// Takes over what the service says.
fn adopt(t: &mut Track, found: &Found, entry: Option<&Entry>) {
    (t.title, t.url, t.total) = (found.title.clone(), found.url.clone(), found.chapters);
    if let Some(e) = entry {
        t.private = e.private;
        (t.entry, t.status, t.read, t.score, t.started_at, t.finished_at) = (e.id, e.status, e.read, e.score, e.started_at, e.finished_at);
    }
}

/// Someone read up to `number`. False if that is nothing new.
fn read_up_to(t: &mut Track, number: f64, today: i64) -> bool {
    let number = number.floor();
    if number <= t.read {
        return false;
    }
    t.read = number;
    if t.started_at == 0 {
        t.started_at = today;
    }
    if t.total > 0 && number >= t.total as f64 {
        t.status = COMPLETED;
        if t.finished_at == 0 {
            t.finished_at = today;
        }
    } else if t.status == PLANNED {
        t.status = READING;
    }
    true
}

impl App {
    /// Who is logged in, also if the service ended that: what the library can be narrowed down to. Each with its key, name and number.
    pub(crate) fn tracked_at(&self) -> Vec<(&'static str, &'static str, i64)> {
        let all = SERVICES.iter().filter(|s| !self.tracking.accounts.get(**s)["user"].is_null());
        all.map(|s| (s.key(), s.name(), s.number())).collect()
    }

    /// Gives the request back when it isn't one of these.
    pub(crate) fn tracking_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        let manga = r["manga"].as_i64().unwrap_or_default();
        let result = match name {
            "trackers" => {
                let facts = self.trackers();
                reply.end("trackers", facts);
                return None;
            }
            "tracks" => {
                self.show_tracks(reply, manga, r["refresh"] == true);
                return None;
            }
            "track_login" | "track_door" | "track_logout" | "track_find" | "track" | "track_set" | "untrack" => Service::named(&r["service"]),
            _ => return Some(reply),
        };
        let service = match result {
            Ok(service) => service,
            Err(fail) => {
                reply.fail(&fail);
                return None;
            }
        };
        match name {
            "track_login" => {
                let text = |name: &str| r[name].as_str().unwrap_or_default().to_string();
                // A password may begin or end with a space.
                let (given, secret) = if service.login("").is_none() { (text("user"), text("password")) } else { (text("token"), String::new()) };
                self.check_login(reply.stop.clone(), service, given.trim().into(), secret, move |_, done| reply.end("done", done));
            }
            "track_door" => self.track_door(reply, service, &r["words"]),
            "track_logout" => {
                let saved = self.tracking.accounts.set(service, Value::Null);
                reply.end("done", saved.map(|()| json!({})));
            }
            "track_find" => {
                let words = r["query"].as_str().unwrap_or_default().to_string();
                self.ask_service(reply, service, move |http| service.find(http, &words), |_, reply, found| {
                    let one = |f: &Found| {
                        json!({ "id": f.id, "title": f.title, "cover": f.cover, "kind": f.kind, "year": f.year, "chapters": f.chapters })
                    };
                    reply.send("found", json!({ "found": found.iter().map(one).collect::<Vec<_>>() }));
                });
            }
            "track" => {
                let id = r["id"].as_i64().unwrap_or_default();
                self.ask_service(reply, service, move |http| service.entry(http, id), move |app, reply, (found, entry)| {
                    let linked = app.link(manga, service, &found, entry.as_ref());
                    app.end_with_tracks(reply, manga, linked);
                });
            }
            "track_set" => {
                let set = self.track_set(manga, service, r);
                self.end_with_tracks(reply, manga, set);
            }
            _ => self.untrack(reply, manga, service, r["there"] == true),
        }
        None
    }

    /// Asks a service on a thread of the pool, and goes on here with its answer.
    fn ask_service<T: Send + 'static>(
        &mut self,
        reply: Reply,
        service: Service,
        what: impl FnOnce(&mut Ask) -> Result<T, Fail> + Send + 'static,
        then: impl FnOnce(&mut App, Reply, T) + Send + 'static,
    ) {
        if let Err(fail) = self.tracking.accounts.token(service) {
            return reply.fail(&fail);
        }
        let accounts = self.tracking.accounts.clone();
        let back = self.back.clone();
        self.pool.run(reply.stop.clone(), move |host| {
            let answer = asked(host, service, &accounts, what);
            back.run(move |app| match answer {
                Ok(answer) => then(app, reply, answer),
                Err(fail) => reply.fail(&fail),
            });
        });
    }

    fn trackers(&mut self) -> Result<Value, Fail> {
        let pending = self.library(|l| l.tracks_pending())?;
        let one = |s: &Service| {
            let account = self.tracking.accounts.get(*s);
            json!({ "service": s.key(), "name": s.name(), "user": account["user"], "ended": account["ended"] == true,
                "password": s.login("").is_none(), "rereads": s.rereads(),
                "waiting": pending.iter().filter(|t| t.service == s.number()).count() })
        };
        Ok(json!({ "trackers": SERVICES.iter().map(one).collect::<Vec<_>>() }))
    }

    fn track_door(&mut self, reply: Reply, service: Service, words: &Value) {
        self.close_door();
        if service.login("").is_none() {
            return reply.error("bad_request");
        }
        let Some(address) = (self.platform.address)() else { return reply.error("no_wifi") };
        let reply = Arc::new(reply);
        let (back, answer) = (self.back.clone(), reply.clone());
        let random = || std::hash::RandomState::new().build_hasher().finish();
        let secret = format!("{:016x}{:016x}{:016x}{:016x}", random(), random(), random(), random());
        let known = secret.clone();
        let pasted = move |text: String| {
            let answer = answer.clone();
            let secret = known.clone();
            back.run(move |app| app.track_pasted(answer, service, text, secret));
        };
        let open = Door::open(address, &service.login(&secret).unwrap_or_default(), words, reply.clone(), pasted);
        match open {
            Ok(door) => self.tracking.door = Some(door),
            Err(fail) => reply.fail(&fail),
        }
    }

    pub(crate) fn close_door(&mut self) {
        self.tracking.door = None;
    }

    /// Someone pasted a login on their phone.
    fn track_pasted(&mut self, reply: Arc<Reply>, service: Service, text: String, secret: String) {
        if reply.cancelled() {
            return;
        }
        self.check_login(reply.stop.clone(), service, text, secret, move |app, done| match done {
            Ok(facts) => {
                if let Some(door) = &app.tracking.door {
                    door.end();
                }
                reply.send("done", facts);
            }
            Err(fail) => reply.send("part", json!({ "error": fail.code, "detail": fail.detail })),
        });
    }

    fn check_login(
        &mut self,
        stop: Stop,
        service: Service,
        pasted: String,
        secret: String,
        then: impl FnOnce(&mut App, Result<Value, Fail>) + Send + 'static,
    ) {
        let back = self.back.clone();
        self.pool.run(stop, move |host| {
            let mut http = Ask::stranger(host);
            let account = service.enter(&mut http, &pasted, &secret).and_then(|mut account| {
                http.token = account["token"].as_str().unwrap_or_default().into();
                account["user"] = service.user(&mut http)?.into();
                Ok(account)
            });
            back.run(move |app| {
                let done = account.and_then(|account| {
                    let user = account["user"].clone();
                    app.tracking.accounts.set(service, account)?;
                    Ok(json!({ "user": user }))
                });
                log::line(&format!("{}: {}", service.name(), if done.is_ok() { "logged in" } else { "not logged in" }));
                then(app, done);
                app.tracking.until = None;
                app.send_tracks();
            });
        });
    }

    /// The user's day. Services know days only, and count them as in UTC.
    fn today(&self) -> i64 {
        (now_ms() + self.shift()).div_euclid(DAY) * DAY
    }

    fn tracks_facts(&mut self, manga: i64) -> Result<Value, Fail> {
        let all = self.library(|l| l.tracks(manga))?;
        let one = |t: &Track| {
            let s = SERVICES.into_iter().find(|s| s.number() == t.service)?;
            let mut facts = json!({ "service": s.key(), "name": s.name(), "title": t.title, "url": t.url, "total": t.total,
                "status": STATUSES[(t.status.clamp(1, 6) - 1) as usize], "read": t.read, "score": t.score, "waiting": t.pending != Pending::Nothing });
            if s.has_dates() {
                (facts["started"], facts["finished"]) = (day_text(t.started_at).into(), day_text(t.finished_at).into());
                facts["undated"] = s.can_undate().into();
            }
            if s.has_private() {
                facts["private"] = t.private.into();
            }
            Some(facts)
        };
        Ok(json!({ "tracks": all.iter().filter_map(one).collect::<Vec<_>>() }))
    }

    fn end_with_tracks(&mut self, reply: Reply, manga: i64, result: Result<(), Fail>) {
        let facts = result.and_then(|()| self.tracks_facts(manga));
        reply.end("tracks", facts);
        self.send_tracks();
    }

    fn show_tracks(&mut self, reply: Reply, manga: i64, refresh: bool) {
        let links = self.library(|l| l.tracks(manga)).unwrap_or_default();
        // What waits here is newer than what is there.
        let ask: Vec<_> = (links.iter().filter(|t| refresh && t.pending == Pending::Nothing))
            .filter_map(|t| {
                let s = SERVICES.into_iter().find(|s| s.number() == t.service)?;
                self.tracking.accounts.token(s).ok()?;
                Some((s, t.remote))
            })
            .collect();
        let (back, accounts) = (self.back.clone(), self.tracking.accounts.clone());
        if ask.is_empty() {
            return self.end_with_tracks(reply, manga, Ok(()));
        }
        self.pool.run(reply.stop.clone(), move |host| {
            let answers: Vec<_> = (ask.into_iter()).map(|(s, id)| (s, id, asked(&mut *host, s, &accounts, |http| s.entry(http, id)))).collect();
            back.run(move |app| {
                let mut result = Ok(());
                for (s, id, answer) in answers {
                    result = result.and(answer.and_then(|(found, entry)| {
                        match app.library(|l| l.track(manga, s.number()))? {
                            // Unless something was read in the meantime.
                            Some(mut t) if t.pending == Pending::Nothing && t.remote == id => {
                                adopt(&mut t, &found, entry.as_ref());
                                app.library(|l| l.save_track(&t))
                            }
                            _ => Ok(()),
                        }
                    }));
                }
                app.end_with_tracks(reply, manga, result);
            });
        });
    }

    fn link(&mut self, manga: i64, service: Service, found: &Found, entry: Option<&Entry>) -> Result<(), Fail> {
        self.stored_manga(manga)?;
        let read = self.library(|l| l.read_up_to(manga, &[]))?;
        let mut t = Track { manga, service: service.number(), remote: found.id, status: PLANNED, ..Default::default() };
        adopt(&mut t, found, entry);
        let further = read_up_to(&mut t, read, self.today());
        t.pending = match entry {
            None => Pending::Chosen,
            Some(_) if further => Pending::Read,
            Some(_) => Pending::Nothing,
        };
        self.library(|l| l.save_track(&t))
    }

    fn track_set(&mut self, manga: i64, service: Service, r: &Value) -> Result<(), Fail> {
        let mut t = self.library(|l| l.track(manga, service.number()))?.ok_or_else(|| Fail::new("not_found"))?;
        let today = self.today();
        if let Some(read) = r["read"].as_f64() {
            // Going back is allowed here, and only here.
            t.read = 0.0;
            if !read_up_to(&mut t, read.max(0.0), today) {
                t.read = 0.0;
            }
        }
        if let Some(score) = r["score"].as_i64() {
            t.score = score.clamp(0, 100);
        }
        if let Some(status) = r["status"].as_str() {
            let status = STATUSES.iter().position(|s| *s == status).ok_or_else(|| Fail::new("bad_request"))?;
            t.status = status as i64 + 1;
            if t.status == REREADING && !service.rereads() {
                return Err(Fail::new("bad_request"));
            }
            if t.status == COMPLETED {
                t.finished_at = if t.finished_at == 0 { today } else { t.finished_at };
                t.read = t.read.max(t.total as f64);
            }
        }
        if service.has_dates() {
            for (name, at) in [("started", &mut t.started_at), ("finished", &mut t.finished_at)] {
                if let Some(day) = r.get(name) {
                    *at = time_of(day).filter(|at| *at != 0 || service.can_undate()).ok_or_else(|| Fail::new("bad_request"))?;
                }
            }
            if (r["started"].is_string() || r["finished"].is_string()) && t.finished_at != 0 && day(t.started_at) > day(t.finished_at) {
                return Err(Fail::new("bad_days"));
            }
        }
        if let Some(private) = r["private"].as_bool().filter(|_| service.has_private()) {
            t.private = private;
        }
        t.pending = Pending::Chosen;
        self.library(|l| l.save_track(&t))
    }

    fn untrack(&mut self, reply: Reply, manga: i64, service: Service, there: bool) {
        let link = self.library(|l| l.track(manga, service.number())).ok().flatten();
        let forget = move |app: &mut App, reply: Reply| {
            let gone = app.library(|l| l.remove_track(manga, service.number()));
            app.end_with_tracks(reply, manga, gone);
        };
        match link {
            Some(t) if there => {
                let remove = move |http: &mut Ask| {
                    // Its number may be another one by now.
                    match service.entry(http, t.remote)?.1 {
                        Some(entry) => service.remove(http, entry.id),
                        None => Ok(()),
                    }
                };
                self.ask_service(reply, service, remove, move |app, reply, ()| forget(app, reply));
            }
            _ => forget(self, reply),
        }
    }

    /// Chapters were read: these, or for none of them, whole manga.
    pub(crate) fn track_read(&mut self, chapters: &[i64], manga: &[i64]) -> Result<(), Fail> {
        if self.incognito {
            return Ok(());
        }
        let mut all = manga.to_vec();
        if let Some(first) = chapters.first() {
            all.push(self.stored_chapter(*first)?.1.id);
        }
        let today = self.today();
        for id in all {
            let source = self.stored_manga(id)?.source;
            if self.is_incognito(source) {
                continue;
            }
            for mut t in self.library(|l| l.tracks(id))? {
                let read = self.library(|l| l.read_up_to(id, if manga.is_empty() { chapters } else { &[] }))?;
                if read_up_to(&mut t, read, today) {
                    t.pending = if t.pending == Pending::Chosen { Pending::Chosen } else { Pending::Read };
                    self.library(|l| l.save_track(&t))?;
                }
            }
        }
        self.send_tracks();
        Ok(())
    }

    /// Tells the services what they don't know yet, one manga after the other.
    pub(crate) fn send_tracks(&mut self) {
        if self.tracking.sending || self.tracking.until.is_some_and(|t| t > Instant::now()) {
            return;
        }
        let pending = self.library(|l| l.tracks_pending()).unwrap_or_default();
        let next = pending.into_iter().find_map(|t| {
            let s = SERVICES.into_iter().find(|s| s.number() == t.service)?;
            self.tracking.accounts.token(s).ok()?;
            Some((s, t))
        });
        let Some((service, sent)) = next else { return };
        self.tracking.sending = true;
        let today = self.today();
        let (back, accounts) = (self.back.clone(), self.tracking.accounts.clone());
        self.pool.run(self.tracking.stop.clone(), move |host| {
            let told = asked(host, service, &accounts, |http| tell(http, service, sent.clone(), today));
            back.run(move |app| {
                app.tracking.sending = false;
                app.track_told(service, sent, told);
            });
        });
    }

    fn track_told(&mut self, service: Service, sent: Track, told: Result<Track, Fail>) {
        let told = match told {
            Ok(told) => told,
            Err(fail) => {
                let hopeless = fail.code == "not_found" || fail.code == "http" && matches!(fail.detail.as_str(), "400" | "403" | "422");
                log::line(&format!("{} was not told: {} {}", service.name(), fail.code, fail.detail));
                if hopeless {
                    // It would be refused for ever, and hold up the others.
                    let refused = Track { pending: Pending::Nothing, ..sent.clone() };
                    if self.save_unless_changed(&sent, &refused).is_err() {
                        return;
                    }
                } else if fail.code != "login_ended" {
                    let wait = if fail.code == "http" { TRACKING_BUSY } else { TRACKING_WAIT };
                    self.tracking.until = Some(Instant::now() + wait);
                    return self.wake_in(wait + Duration::from_millis(50));
                }
                return self.send_tracks();
            }
        };
        let saved = self.save_unless_changed(&sent, &told);
        log::line(&format!("{} knows: chapter {} read", service.name(), told.read));
        self.tell("tracked", json!({ "manga": sent.manga }));
        // A library that can't be written would be told of the same for ever.
        if saved.is_ok() {
            if service == Service::MangaUpdates {
                self.tracking.until = Some(Instant::now() + TRACKING_SPACE);
                return self.wake_in(TRACKING_SPACE + Duration::from_millis(50));
            }
            self.send_tracks();
        }
    }

    /// Read on, changed or unlinked while a service was told: what is here now is still to be told.
    fn save_unless_changed(&mut self, sent: &Track, now: &Track) -> Result<(), Fail> {
        if self.library(|l| l.track(sent.manga, sent.service))?.as_ref() != Some(sent) {
            return Ok(());
        }
        self.library(|l| l.save_track(now))
    }
}

/// Asks a service as the one who is logged in, and notes when it no longer accepts that.
fn asked<T>(host: &mut dyn Host, service: Service, accounts: &Accounts, what: impl FnOnce(&mut Ask) -> Result<T, Fail>) -> Result<T, Fail> {
    let mut http = Ask::new(host, service, accounts)?;
    let answer = what(&mut http);
    if answer.as_ref().is_err_and(|fail| fail.code == "login_ended") {
        accounts.ended(service, &http.token);
    }
    answer
}

/// Tells a service about one manga. What is known afterwards.
fn tell(http: &mut Ask, service: Service, mut t: Track, today: i64) -> Result<Track, Fail> {
    if t.pending == Pending::Read {
        let (found, entry) = service.entry(http, t.remote)?;
        if let Some(there) = &entry {
            let read = t.read;
            // Only the number goes there: the rest may have been changed on the site.
            adopt(&mut t, &found, entry.as_ref());
            if there.read >= read || !read_up_to(&mut t, read, today) {
                t.pending = Pending::Nothing;
                return Ok(t);
            }
        }
    }
    t.entry = service.save(http, t.remote, &entry_of(&t))?;
    t.pending = Pending::Nothing;
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days() {
        assert_eq!(day(0), (1970, 1, 1));
        for (date, ms) in [((2000, 2, 29), 951_782_400_000), ((2026, 12, 31), 1_798_675_200_000), ((1969, 12, 31), -DAY)] {
            assert_eq!((from_day(date.0, date.1, date.2), day(ms), day(ms + DAY - 1)), (ms, date, date));
        }
    }

    #[test]
    fn days_as_text() {
        assert_eq!((day_text(0), day_text(951_782_400_000).as_deref()), (None, Some("2000-02-29")));
        assert_eq!((time_of(&json!("2000-02-29")), time_of(&Value::Null)), (Some(951_782_400_000), Some(0)));
        for wrong in [json!("2001-02-29"), json!("2001-13-01"), json!("2001-00-01"), json!("2001-01"), json!("x"), json!(5)] {
            assert_eq!(time_of(&wrong), None, "{wrong}");
        }
    }

    #[test]
    fn what_was_copied() {
        for text in ["abc.def", " abc.\n def ", "https://anilist.co/api/v2/oauth/pin#access_token=abc.def&token_type=Bearer"] {
            assert_eq!(value_in(text, "access_token"), "abc.def");
        }
        assert_eq!(value_in("http://localhost/oauth?state=1&code=abc", "code"), "abc");
    }

    #[test]
    fn reading_on() {
        let mut t = Track { status: PLANNED, total: 12, ..Default::default() };
        assert!(!read_up_to(&mut t, 0.5, DAY));
        assert!(read_up_to(&mut t, 3.5, DAY) && t.read == 3.0 && t.status == READING && t.started_at > 0 && t.finished_at == 0);
        assert!(!read_up_to(&mut t, 2.0, DAY), "a list never loses chapters");
        assert!(read_up_to(&mut t, 12.0, DAY) && t.status == COMPLETED && t.finished_at > 0);
    }
}
