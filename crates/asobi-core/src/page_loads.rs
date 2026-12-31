//! Loads pages: several at once, first those someone waits for, then some ahead onto the card (D40).
//!
//! An extension runs on one thread, and fetching takes most of the time. So it only says what it would ask for, a thread of
//! `Loads::pool` fetches that, and the extension finishes the picture. Where that doesn't work it does all by itself, page by page.
//!
//! Everything about which page is next happens on the core's thread.

use crate::app::{App, Back, Pages};
use crate::cache::key;
use crate::limits::{pages_at_once, PAGES_AT_FIRST, PAGE_LISTS, PAGE_LIST_OLD};
use crate::network::{stopped, MakeHost, Stop};
use crate::pool::Pool;
use crate::reading::picture;
use crate::workers::Workers;
use crate::{log, Fail, Reply};
use asobi_engine::{Error, HttpResponse, Page, Prepared};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A chapter's list of pages, in memory.
pub(crate) struct List {
    chapter: i64,
    pub pages: Pages,
    /// When the source gave it. None: it was on the card.
    asked: Option<Instant>,
}

/// Which chapter, and who has it.
#[derive(Clone)]
pub(crate) struct Place {
    pub chapter: i64,
    pub info: Arc<asobi_engine::Chapter>,
    pub source: i64,
    /// Its extension, or why there is none.
    pub package: Result<String, Fail>,
    pub settings: String,
}

impl Place {
    // Other settings may mean other pictures. An update rarely does, and what was read offline should stay readable.
    fn page_key(&self, index: usize) -> String {
        key(&["page", &self.source.to_string(), &self.settings, &self.info.url, &index.to_string()])
    }
    pub fn list_key(&self) -> String {
        key(&["pages", &self.source.to_string(), &self.settings, &self.info.url])
    }
}

#[derive(PartialEq)]
enum State {
    /// Whether the card has it.
    Looking,
    Waiting,
    /// `listing`: it asks for the chapter's list first.
    Running { listing: bool },
    /// Sent, and being written to the card.
    Keeping,
}

struct Job {
    number: u64,
    place: Place,
    index: usize,
    stop: Stop,
    replies: Vec<Reply>,
    state: State,
    /// It failed with an old list, and tries once more with a new one.
    again: bool,
}

/// Pages to have on the card before someone wants them.
struct Ahead {
    place: Place,
    all: Vec<usize>,
    /// Not started yet.
    left: Vec<usize>,
    /// Not tried again while this chapter is open.
    failed: HashSet<usize>,
    /// Until all are there.
    reply: Option<Reply>,
}

pub(crate) struct Loads {
    pub pool: Pool,
    most: usize,
    count: u64,
    jobs: Vec<Job>,
    ahead: Option<Ahead>,
    /// The number of the last request for that.
    last_ahead: u64,
    /// Pages that came since another chapter was asked for.
    came: (i64, usize),
    /// Sources whose extensions must fetch by themselves.
    whole: HashSet<i64>,
}

impl Loads {
    pub fn new(host: &MakeHost, memory: usize) -> Loads {
        let most = pages_at_once(memory);
        let pool = Pool::new(host, most);
        Loads { pool, most, count: 0, jobs: Vec::new(), ahead: None, last_ahead: 0, came: (0, 0), whole: HashSet::new() }
    }

    pub fn stop(&mut self) {
        self.jobs.drain(..).for_each(|j| j.stop.store(true, Ordering::Relaxed));
        self.ahead = None;
    }

    /// Stops what nobody wants any more.
    fn tidy(&mut self) {
        if self.ahead.as_ref().is_some_and(|a| a.reply.as_ref().is_some_and(Reply::cancelled)) {
            self.ahead = None;
        }
        let ahead = &self.ahead;
        self.jobs.retain_mut(|j| {
            j.replies.retain(|r| !r.cancelled());
            let wanted = !j.replies.is_empty()
                || j.state == State::Keeping
                || ahead.as_ref().is_some_and(|a| a.place.chapter == j.place.chapter && a.all.contains(&j.index));
            if !wanted {
                j.stop.store(true, Ordering::Relaxed);
            }
            wanted
        });
    }

    fn running(&self) -> usize {
        self.jobs.iter().filter(|j| matches!(j.state, State::Running { .. })).count()
    }

    /// The next page to start, as its place in `jobs`.
    fn next(&mut self) -> Option<usize> {
        let running = self.running();
        // The first ones get more of the line, as in Mihon.
        let most = if self.came.1 < PAGES_AT_FIRST { self.most.min(PAGES_AT_FIRST) } else { self.most };
        if running >= most {
            return None;
        }
        let listing = |chapter| {
            self.jobs.iter().any(|j| j.place.chapter == chapter && j.state == State::Running { listing: true })
        };
        // One question for the list is enough.
        let may_start = |j: &Job| j.state == State::Looking || j.state == State::Waiting && !listing(j.place.chapter);
        if let Some(next) = self.jobs.iter().position(may_start) {
            // In the order they were asked for: a later one waits until it is clear whether this one is on the card.
            return Some(next).filter(|at| self.jobs[*at].state == State::Waiting);
        }
        // One thread stays free for a page that someone wants to see.
        let ahead = self.ahead.as_mut()?;
        if running + 1 >= most || self.jobs.iter().any(|j| j.place.chapter == ahead.place.chapter && j.state == State::Running { listing: true }) {
            return None;
        }
        while !ahead.left.is_empty() {
            let index = ahead.left.remove(0);
            if !self.jobs.iter().any(|j| j.place.chapter == ahead.place.chapter && j.index == index) {
                let place = ahead.place.clone();
                return Some(self.add(place, index, None));
            }
        }
        None
    }

    fn add(&mut self, place: Place, index: usize, reply: Option<Reply>) -> usize {
        self.count += 1;
        let replies = reply.into_iter().collect();
        self.jobs.push(Job { number: self.count, place, index, stop: Stop::default(), replies, state: State::Waiting, again: false });
        self.jobs.len() - 1
    }
}

impl App {
    pub(crate) fn list(&self, chapter: i64) -> Option<&List> {
        self.lists.iter().find(|l| l.chapter == chapter)
    }

    fn forget_list(&mut self, chapter: i64) {
        self.lists.retain(|l| l.chapter != chapter);
    }

    /// `new`: from the source, so the card should have it too.
    pub(crate) fn keep_list(&mut self, place: &Place, pages: Pages, new: bool) {
        self.forget_list(place.chapter);
        if self.lists.len() >= PAGE_LISTS {
            self.lists.remove(0);
        }
        self.lists.push(List { chapter: place.chapter, pages: pages.clone(), asked: new.then(Instant::now) });
        if new {
            let (cache, key) = (self.pages_on_card.clone(), place.list_key());
            self.pool.run(Stop::default(), move |_| {
                let list: Vec<&Value> = pages.iter().map(Page::to_keep).collect();
                if let Err(e) = cache.put(&key, json!(list).to_string().as_bytes()) {
                    log::line(&format!("a list of pages was not kept: {e}"));
                }
            });
        }
    }

    pub(crate) fn page(&mut self, reply: Reply, place: Place, index: usize, fresh: bool) {
        if fresh {
            // Addresses can expire: a second try asks for new ones.
            self.forget_list(place.chapter);
            return self.load_page(reply, place, index, true);
        }
        self.load_page(reply, place, index, false);
    }

    fn load_page(&mut self, reply: Reply, place: Place, index: usize, fresh: bool) {
        let loads = &mut self.loads;
        // Whoever wants another picture than the one the card has, or is about to have, doesn't wait for that one.
        let same = |j: &&mut Job| {
            j.place.chapter == place.chapter && j.index == index && !(fresh && matches!(j.state, State::Looking | State::Keeping))
        };
        if let Some(job) = loads.jobs.iter_mut().find(same) {
            job.replies.push(reply);
            return self.load_pages();
        }
        if loads.came.0 != place.chapter {
            loads.came = (place.chapter, 0);
        }
        let key = place.page_key(index);
        let at = loads.add(place, index, Some(reply));
        if !fresh {
            let job = &mut loads.jobs[at];
            job.state = State::Looking;
            let (number, cache, back) = (job.number, self.pages_on_card.clone(), self.back.clone());
            self.pool.run(job.stop.clone(), move |_| {
                let found = cache.get(&key);
                back.run(move |app| app.page_looked(number, found));
            });
        }
        self.load_pages();
    }

    fn page_looked(&mut self, number: u64, found: Option<Vec<u8>>) {
        let Some(at) = self.loads.jobs.iter().position(|j| j.number == number) else { return };
        match found {
            Some(bytes) => {
                let mut replies = self.loads.jobs.remove(at).replies;
                let last = replies.pop();
                replies.iter().for_each(|r| r.data("image", bytes.clone()));
                if let Some(last) = last {
                    last.data("image", bytes);
                }
            }
            None => self.loads.jobs[at].state = State::Waiting,
        }
        self.load_pages();
    }

    /// Loads `count` pages from `from` onto the card. Takes the place of the last such request.
    pub(crate) fn ahead(&mut self, reply: Reply, place: Place, from: usize, count: usize) {
        let pages = self.list(place.chapter).map_or(0, |l| l.pages.len());
        let all: Vec<usize> = (from..pages.min(from.saturating_add(count))).collect();
        self.loads.last_ahead = reply.id;
        let (cache, back) = (self.pages_on_card.clone(), self.back.clone());
        self.pool.run(reply.stop.clone(), move |_| {
            let left: Vec<usize> = all.iter().copied().filter(|i| !cache.has(&place.page_key(*i))).collect();
            back.run(move |app| {
                // Two threads may have looked at once, and the later one been faster.
                if app.loads.last_ahead != reply.id {
                    return reply.error("cancelled");
                }
                let before = app.loads.ahead.take();
                if let Some(reply) = before.as_ref().and_then(|a| a.reply.as_ref()) {
                    reply.error("cancelled");
                }
                let failed = before.filter(|a| a.place.chapter == place.chapter).map(|a| a.failed).unwrap_or_default();
                let left = left.into_iter().filter(|i| !failed.contains(i)).collect();
                app.loads.ahead = Some(Ahead { place, all, left, failed, reply: Some(reply) });
                app.load_pages();
            });
        });
    }

    /// Starts as many as may run at once.
    pub(crate) fn load_pages(&mut self) {
        self.loads.tidy();
        while let Some(at) = self.loads.next() {
            let job = &self.loads.jobs[at];
            let package = match &job.place.package {
                Ok(package) => package.clone(),
                Err(fail) => {
                    self.page_done(job.number, Err(fail.clone()));
                    continue;
                }
            };
            let list = self.list(job.place.chapter).map(|l| l.pages.clone());
            let load = Load {
                number: job.number,
                package,
                whole: self.loads.whole.contains(&job.place.source),
                place: job.place.clone(),
                index: job.index,
                stop: job.stop.clone(),
                list,
                workers: self.workers.clone(),
                pool: self.loads.pool.clone(),
                back: self.back.clone(),
            };
            self.loads.jobs[at].state = State::Running { listing: load.list.is_none() };
            load.prepare();
        }
        let loads = &mut self.loads;
        let done = loads.ahead.as_ref().is_some_and(|a| {
            a.left.is_empty() && !loads.jobs.iter().any(|j| j.place.chapter == a.place.chapter && a.all.contains(&j.index))
        });
        if done {
            // The rest stays, for what failed.
            if let Some(reply) = loads.ahead.as_mut().and_then(|a| a.reply.take()) {
                reply.send("done", json!({}));
            }
        }
    }

    fn page_done(&mut self, number: u64, result: Result<Vec<u8>, Fail>) {
        // Without a job, nobody wanted it any more.
        let Some(at) = self.loads.jobs.iter().position(|j| j.number == number) else { return };
        match result {
            Ok(bytes) => {
                let job = &mut self.loads.jobs[at];
                job.state = State::Keeping;
                for reply in job.replies.drain(..) {
                    reply.data("image", bytes.clone());
                }
                self.loads.came.1 += usize::from(self.loads.came.0 == self.loads.jobs[at].place.chapter);
                let (cache, back, key) = (self.pages_on_card.clone(), self.back.clone(), self.loads.jobs[at].place.page_key(self.loads.jobs[at].index));
                self.pool.run(Stop::default(), move |_| {
                    if let Err(e) = cache.put(&key, &bytes) {
                        log::line(&format!("an image was not kept: {e}"));
                    }
                    back.run(move |app| app.page_kept(number));
                });
            }
            Err(fail) => {
                let job = &self.loads.jobs[at];
                let chapter = job.place.chapter;
                let old = self.list(chapter).is_none_or(|l| l.asked.is_none_or(|a| a.elapsed() > PAGE_LIST_OLD));
                if old && !job.again && job.place.package.is_ok() && may_be_the_address(&fail.code) {
                    self.forget_list(chapter);
                    let job = &mut self.loads.jobs[at];
                    (job.again, job.state) = (true, State::Waiting);
                } else {
                    log::line(&format!("page {} not shown: {} {}", job.index + 1, fail.code, fail.detail));
                    let job = self.loads.jobs.remove(at);
                    job.replies.iter().for_each(|r| r.fail(&fail));
                    // The others would hardly fare better. Turning a page tries the next ones.
                    if let Some(ahead) = self.loads.ahead.as_mut().filter(|a| a.place.chapter == chapter) {
                        ahead.failed.insert(job.index);
                        ahead.left.clear();
                    }
                }
            }
        }
        self.load_pages();
    }

    fn page_kept(&mut self, number: u64) {
        let Some(at) = self.loads.jobs.iter().position(|j| j.number == number) else { return };
        let job = self.loads.jobs.remove(at);
        // They asked while it was written.
        for reply in job.replies {
            self.page(reply, job.place.clone(), job.index, false);
        }
        self.load_pages();
    }
}

/// Whether a new list of pages may help. Not where the network failed.
fn may_be_the_address(code: &str) -> bool {
    matches!(code, "http" | "source" | "empty" | "not_a_picture" | "browser")
}

/// One page on its way between the threads.
struct Load {
    number: u64,
    package: String,
    place: Place,
    index: usize,
    stop: Stop,
    list: Option<Pages>,
    /// The extension fetches by itself.
    whole: bool,
    workers: Workers,
    pool: Pool,
    back: Back,
}

impl Load {
    fn prepare(mut self) {
        let (workers, package, stop) = (self.workers.clone(), self.package.clone(), self.stop.clone());
        workers.run(&package, stop.clone(), move |extension| {
            let e = match extension {
                Ok(e) => e,
                Err(e) => return self.end(Err(e.clone())),
            };
            let source = self.place.source;
            if self.list.is_none() {
                match e.pages(source, &self.place.info) {
                    Ok(pages) => {
                        let (place, pages) = (self.place.clone(), Arc::new(pages));
                        self.list = Some(pages.clone());
                        let number = self.number;
                        self.back.run(move |app| {
                            if let Some(job) = app.loads.jobs.iter_mut().find(|j| j.number == number) {
                                job.state = State::Running { listing: false };
                            }
                            app.keep_list(&place, pages, true);
                            app.load_pages();
                        });
                    }
                    Err(e) => return self.end(Err(e)),
                }
            }
            let Some(page) = self.list.as_ref().and_then(|l| l.get(self.index)) else {
                return self.end(Err(Error::new("source", "the chapter has fewer pages now")));
            };
            if self.whole {
                let image = e.image(source, page);
                return self.end(image.map(|i| i.bytes));
            }
            let prepared = match e.prepare_image(source, page) {
                Ok(prepared) => prepared,
                Err(e) => return self.end(Err(e)),
            };
            let pool = self.pool.clone();
            if prepared.wait > 0 {
                pool.run(stop, move |_| {
                    let until = Instant::now() + Duration::from_millis(prepared.wait);
                    while !stopped() && Instant::now() < until {
                        std::thread::sleep(Duration::from_millis(10).min(until.saturating_duration_since(Instant::now())));
                    }
                    self.prepare();
                });
            } else if let Some(request) = prepared.request.clone() {
                pool.run(stop, move |host| {
                    let answer = host.http(&request);
                    self.finish(prepared, answer);
                });
            } else {
                let image = e.image(source, page);
                self.by_itself(image.is_ok());
                self.end(image.map(|i| i.bytes));
            }
        });
    }

    fn finish(self, prepared: Prepared, answer: Result<HttpResponse, String>) {
        let (workers, package, stop) = (self.workers.clone(), self.package.clone(), self.stop.clone());
        workers.run(&package, stop, move |extension| {
            let image = extension.map_err(Error::clone).and_then(|e| e.finish_image(self.place.source, &prepared, answer));
            self.by_itself(matches!(image, Ok((_, false))));
            self.end(image.map(|(i, _)| i.bytes));
        });
    }

    /// From now on this source's extension fetches its pages.
    fn by_itself(&self, on: bool) {
        if on {
            let (source, package) = (self.place.source, self.package.clone());
            self.back.run(move |app| {
                if app.loads.whole.insert(source) {
                    log::line(&format!("{package} loads its pages one by one"));
                }
            });
        }
    }

    /// On the extension's thread.
    fn end(self, result: Result<Vec<u8>, Error>) {
        let result = result.map_err(Fail::from).and_then(picture);
        if let Ok(bytes) = &result {
            asobi_engine::hand_over(bytes.capacity());
        }
        let number = self.number;
        self.back.run(move |app| app.page_done(number, result));
    }
}
