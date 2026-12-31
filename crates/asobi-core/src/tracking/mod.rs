//! Tracking: what someone reads here goes into their list at a service such as AniList (docs/specs/tracking.md).
//!
//! | Request | Events |
//! |---|---|
//! | `trackers` | `trackers`: a list of `service`, `name`, `user` (null: not logged in), `ended`: the service no longer accepts the login, `waiting`: how many manga it wasn't told about yet, `login`: the address of the page to log in |
//! | `track_login` with `service`, `token` | `done` with `user` |
//! | `track_door` with `service` and `words` (`title`, `open`, `paste`, `button`, `sent`): a page for a phone in the same Wi-Fi, until someone has logged in there or this is cancelled | `part` with `address`, to be typed on the phone; `part` with `error` for each login that is no good; `done` with `user` |
//! | `track_logout` with `service`: the links stay | `done` |
//! | `track_find` with `service`, `query` | `found`: a list of `id`, `title`, `cover`, `kind`, `year`, `chapters` (0: nobody knows) |
//! | `tracks` with `manga`, perhaps `refresh`: ask the services | `tracks`: a list of `service`, `name`, `title`, `url`, `total`, `status`, `read`, `score` (of 100), `waiting` |
//! | `track` with `manga`, `service`, `id`: links them. What was read more, here or there, counts | `tracks` |
//! | `track_set` with `manga`, `service` and `status`, `read` or `score` | `tracks` |
//! | `untrack` with `manga`, `service`, perhaps `there`: takes it out of the list at the service too | `tracks` |
//!
//! By itself: `tracked` with `manga` when a service was told.
//!
//! A `status` is `reading`, `completed`, `on_hold`, `dropped`, `planned` or `rereading`.
//! Errors of their own: `not_logged_in`, `login_ended`, `no_wifi`, `no_door`.

mod anilist;

use crate::app::{read_json, replace_file, App};
use crate::door::Door;
use crate::limits::{TRACKING_BUSY, TRACKING_WAIT};
use crate::network::Stop;
use crate::{log, Fail, Reply};
use asobi_db::{now_ms, Pending, Track};
use asobi_engine::{Host, HttpRequest};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Service {
    AniList,
}

const SERVICES: [Service; 1] = [Service::AniList];
const STATUSES: [&str; 6] = ["reading", "completed", "on_hold", "dropped", "planned", "rereading"];
const READING: i64 = 1;
const COMPLETED: i64 = 2;
const PLANNED: i64 = 5;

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

struct User {
    name: String,
}

impl Service {
    fn named(name: &Value) -> Result<Service, Fail> {
        SERVICES.into_iter().find(|s| *name == s.key()).ok_or_else(|| Fail::new("bad_request"))
    }
    /// For requests, and for the file with the accounts.
    fn key(self) -> &'static str {
        match self {
            Service::AniList => "anilist",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Service::AniList => "AniList",
        }
    }
    /// The page where someone allows this app to change their list. The number says which app asks; it is no secret.
    fn login(self) -> &'static str {
        match self {
            // Afterwards AniList shows the token, to be copied.
            Service::AniList => "https://anilist.co/api/v2/oauth/authorize?client_id=62523&response_type=token",
        }
    }
    /// In the library: Mihon's number.
    fn number(self) -> i64 {
        match self {
            Service::AniList => 2,
        }
    }
    fn user(self, http: &mut Ask) -> Result<User, Fail> {
        match self {
            Service::AniList => anilist::user(http),
        }
    }
    fn find(self, http: &mut Ask, words: &str) -> Result<Vec<Found>, Fail> {
        match self {
            Service::AniList => anilist::find(http, words),
        }
    }
    fn entry(self, http: &mut Ask, id: i64) -> Result<(Found, Option<Entry>), Fail> {
        match self {
            Service::AniList => anilist::entry(http, id),
        }
    }
    fn save(self, http: &mut Ask, id: i64, e: &Entry) -> Result<i64, Fail> {
        match self {
            Service::AniList => anilist::save(http, id, e),
        }
    }
    fn remove(self, http: &mut Ask, entry: i64) -> Result<(), Fail> {
        match self {
            Service::AniList => anilist::remove(http, entry),
        }
    }
}

/// The way to a service, for one user.
struct Ask<'a> {
    host: &'a mut dyn Host,
    token: String,
}

impl Ask<'_> {
    fn json(&mut self, method: &str, address: &str, kind: &str, body: Option<String>) -> Result<Value, Fail> {
        let headers = vec![
            ("Authorization".into(), format!("Bearer {}", self.token)),
            ("Accept".into(), "application/json".into()),
            ("Content-Type".into(), kind.into()),
            ("User-Agent".into(), concat!("Asobiyomi/", env!("CARGO_PKG_VERSION")).into()),
        ];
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
fn token_in(text: &str) -> String {
    let text: String = text.split_whitespace().collect();
    match text.split_once("access_token=") {
        Some((_, rest)) => rest.split('&').next().unwrap_or_default().into(),
        None => text,
    }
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

/// The start of a day, as a time.
fn from_day(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
    let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    (era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468) * DAY
}

#[derive(Default)]
pub(crate) struct Tracking {
    /// By service: `token`, `user`, `ended`. In a file of its own: it must be in no log and no backup.
    accounts: Value,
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
        Tracking { accounts: read_json(&dir.join(ACCOUNTS)), ..Default::default() }
    }

    fn token(&self, s: Service) -> Result<String, Fail> {
        let account = &self.accounts[s.key()];
        match account["token"].as_str() {
            _ if account["ended"] == true => Err(Fail::new("login_ended")),
            Some(token) => Ok(token.into()),
            None => Err(Fail::new("not_logged_in")),
        }
    }
}

pub(crate) const ACCOUNTS: &str = "accounts.json";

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
fn read_up_to(t: &mut Track, number: f64) -> bool {
    let number = number.floor();
    if number <= t.read {
        return false;
    }
    t.read = number;
    if t.started_at == 0 {
        t.started_at = now_ms();
    }
    if t.total > 0 && number >= t.total as f64 {
        t.status = COMPLETED;
        if t.finished_at == 0 {
            t.finished_at = now_ms();
        }
    } else if t.status == PLANNED {
        t.status = READING;
    }
    true
}

impl App {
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
            "track_login" => self.track_login(reply, service, r["token"].as_str().unwrap_or_default().trim().to_string()),
            "track_door" => self.track_door(reply, service, &r["words"]),
            "track_logout" => {
                let saved = self.set_account(service, Value::Null);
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
        let token = match self.tracking.token(service) {
            Ok(token) => token,
            Err(fail) => return reply.fail(&fail),
        };
        let back = self.back.clone();
        self.pool.run(reply.stop.clone(), move |host| {
            let answer = what(&mut Ask { host, token });
            back.run(move |app| match answer {
                Ok(answer) => then(app, reply, answer),
                Err(fail) => {
                    app.login_may_have_ended(service, &fail);
                    reply.fail(&fail);
                }
            });
        });
    }

    fn set_account(&mut self, service: Service, account: Value) -> Result<(), Fail> {
        if !self.tracking.accounts.is_object() {
            self.tracking.accounts = json!({});
        }
        self.tracking.accounts[service.key()] = account;
        replace_file(&self.dir.join(ACCOUNTS), self.tracking.accounts.to_string().as_bytes()).map_err(|e| {
            log::line(&format!("accounts not saved: {e}"));
            Fail::new("storage")
        })
    }

    fn login_may_have_ended(&mut self, service: Service, fail: &Fail) {
        if fail.code == "login_ended" && self.tracking.token(service).is_ok() {
            log::line(&format!("{}: the login has ended", service.name()));
            let mut account = self.tracking.accounts[service.key()].clone();
            account["ended"] = true.into();
            let _ = self.set_account(service, account);
        }
    }

    fn trackers(&mut self) -> Result<Value, Fail> {
        let pending = self.library(|l| l.tracks_pending())?;
        let one = |s: &Service| {
            let account = &self.tracking.accounts[s.key()];
            json!({ "service": s.key(), "name": s.name(), "user": account["user"], "ended": account["ended"] == true, "login": s.login(),
                "waiting": pending.iter().filter(|t| t.service == s.number()).count() })
        };
        Ok(json!({ "trackers": SERVICES.iter().map(one).collect::<Vec<_>>() }))
    }

    fn track_door(&mut self, reply: Reply, service: Service, words: &Value) {
        self.close_door();
        let Some(address) = (self.platform.address)() else { return reply.error("no_wifi") };
        let reply = Arc::new(reply);
        let (back, answer) = (self.back.clone(), reply.clone());
        let pasted = move |text: String| {
            let answer = answer.clone();
            back.run(move |app| app.track_pasted(answer, service, &text));
        };
        let open = Door::open(address, service.login(), words, reply.clone(), pasted);
        match open {
            Ok(door) => self.tracking.door = Some(door),
            Err(fail) => reply.fail(&fail),
        }
    }

    pub(crate) fn close_door(&mut self) {
        self.tracking.door = None;
    }

    /// Someone pasted a login on their phone.
    fn track_pasted(&mut self, reply: Arc<Reply>, service: Service, text: &str) {
        if reply.cancelled() {
            return;
        }
        self.check_login(reply.stop.clone(), service, token_in(text), move |app, done| match done {
            Ok(facts) => {
                if let Some(door) = &app.tracking.door {
                    door.end();
                }
                reply.send("done", facts);
            }
            Err(fail) => reply.send("part", json!({ "error": fail.code, "detail": fail.detail })),
        });
    }

    fn track_login(&mut self, reply: Reply, service: Service, token: String) {
        self.check_login(reply.stop.clone(), service, token, move |_, done| reply.end("done", done));
    }

    fn check_login(&mut self, stop: Stop, service: Service, token: String, then: impl FnOnce(&mut App, Result<Value, Fail>) + Send + 'static) {
        let back = self.back.clone();
        self.pool.run(stop, move |host| {
            let user = service.user(&mut Ask { host, token: token.clone() });
            back.run(move |app| {
                let done = user.and_then(|user| {
                    app.set_account(service, json!({ "token": token, "user": user.name }))?;
                    Ok(json!({ "user": user.name }))
                });
                log::line(&format!("{}: {}", service.name(), if done.is_ok() { "logged in" } else { "not logged in" }));
                then(app, done);
                app.tracking.until = None;
                app.send_tracks();
            });
        });
    }

    fn tracks_facts(&mut self, manga: i64) -> Result<Value, Fail> {
        let all = self.library(|l| l.tracks(manga))?;
        let one = |t: &Track| {
            let s = SERVICES.into_iter().find(|s| s.number() == t.service)?;
            Some(json!({ "service": s.key(), "name": s.name(), "title": t.title, "url": t.url, "total": t.total,
                "status": STATUSES[(t.status.clamp(1, 6) - 1) as usize], "read": t.read, "score": t.score, "waiting": t.pending != Pending::Nothing }))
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
                Some((s, t.remote, self.tracking.token(s).ok()?))
            })
            .collect();
        let back = self.back.clone();
        if ask.is_empty() {
            return self.end_with_tracks(reply, manga, Ok(()));
        }
        self.pool.run(reply.stop.clone(), move |host| {
            let answers: Vec<_> = (ask.into_iter()).map(|(s, id, token)| (s, id, s.entry(&mut Ask { host: &mut *host, token }, id))).collect();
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
                    if let Err(fail) = &result {
                        app.login_may_have_ended(s, fail);
                    }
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
        let further = read_up_to(&mut t, read);
        t.pending = match entry {
            None => Pending::Chosen,
            Some(_) if further => Pending::Read,
            Some(_) => Pending::Nothing,
        };
        self.library(|l| l.save_track(&t))
    }

    fn track_set(&mut self, manga: i64, service: Service, r: &Value) -> Result<(), Fail> {
        let mut t = self.library(|l| l.track(manga, service.number()))?.ok_or_else(|| Fail::new("not_found"))?;
        if let Some(read) = r["read"].as_f64() {
            // Going back is allowed here, and only here.
            t.read = 0.0;
            if !read_up_to(&mut t, read.max(0.0)) {
                t.read = 0.0;
            }
        }
        if let Some(score) = r["score"].as_i64() {
            t.score = score.clamp(0, 100);
        }
        if let Some(status) = r["status"].as_str() {
            let status = STATUSES.iter().position(|s| *s == status).ok_or_else(|| Fail::new("bad_request"))?;
            t.status = status as i64 + 1;
            if t.status == COMPLETED {
                t.finished_at = if t.finished_at == 0 { now_ms() } else { t.finished_at };
                t.read = t.read.max(t.total as f64);
            }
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
        for id in all {
            for mut t in self.library(|l| l.tracks(id))? {
                let read = self.library(|l| l.read_up_to(id, if manga.is_empty() { chapters } else { &[] }))?;
                if read_up_to(&mut t, read) {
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
            Some((s, self.tracking.token(s).ok()?, t))
        });
        let Some((service, token, sent)) = next else { return };
        self.tracking.sending = true;
        let back = self.back.clone();
        self.pool.run(self.tracking.stop.clone(), move |host| {
            let mut http = Ask { host, token };
            let told = tell(&mut http, service, sent.clone());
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
                self.login_may_have_ended(service, &fail);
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

/// Tells a service about one manga. What is known afterwards.
fn tell(http: &mut Ask, service: Service, mut t: Track) -> Result<Track, Fail> {
    if t.pending == Pending::Read {
        let (found, entry) = service.entry(http, t.remote)?;
        if let Some(there) = &entry {
            let read = t.read;
            // Only the number goes there: the rest may have been changed on the site.
            adopt(&mut t, &found, entry.as_ref());
            if there.read >= read || !read_up_to(&mut t, read) {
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
    fn what_was_copied() {
        for text in ["abc.def", " abc.\n def ", "https://anilist.co/api/v2/oauth/pin#access_token=abc.def&token_type=Bearer"] {
            assert_eq!(token_in(text), "abc.def");
        }
    }

    #[test]
    fn reading_on() {
        let mut t = Track { status: PLANNED, total: 12, ..Default::default() };
        assert!(!read_up_to(&mut t, 0.5));
        assert!(read_up_to(&mut t, 3.5) && t.read == 3.0 && t.status == READING && t.started_at > 0 && t.finished_at == 0);
        assert!(!read_up_to(&mut t, 2.0), "a list never loses chapters");
        assert!(read_up_to(&mut t, 12.0) && t.status == COMPLETED && t.finished_at > 0);
    }
}
