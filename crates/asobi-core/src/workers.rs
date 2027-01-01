//! The extensions that are open, each on a thread of its own: dexvm keeps its state per thread, an extension waits while its
//! request is on the network, and a thread that ends gives back all its memory.
//!
//! At most [`OPEN_EXTENSIONS`] are open. A job for another one closes the one that was idle longest, or waits.

use crate::limits::{extension_most, EXTENSION_GROWTH, EXTENSION_STACK, OPEN_EXTENSIONS};
use crate::network::{spent, stop_with, user_agent, Counted, MakeHost, Stop};
use crate::signature::signer;
use crate::{lock, log};
use asobi_engine::{give_back, paused, set_host, set_memory_guard, thread_memory, Error, Extension};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const SLOW: Duration = Duration::from_secs(5);

/// What to do with an extension, or with the reason why it didn't open.
type Work = Box<dyn FnOnce(Result<&Extension, &Error>) + Send>;

struct Job {
    stop: Stop,
    work: Work,
}

struct Open {
    jobs: Sender<Job>,
    /// Given and not finished.
    busy: usize,
    /// When it was last given something, as a count.
    used: u64,
    number: u64,
}

#[derive(Clone)]
struct Installed {
    file: PathBuf,
    /// Whose signature the file must have (signature.rs).
    key: String,
    preferences: String,
}

#[derive(Default)]
struct State {
    installed: HashMap<String, Installed>,
    open: HashMap<String, Open>,
    waiting: VecDeque<(String, Job)>,
    threads: Vec<JoinHandle<()>>,
    count: u64,
    closing: bool,
}

struct Shared {
    state: Mutex<State>,
    host: MakeHost,
}

#[derive(Clone)]
pub struct Workers(Arc<Shared>);

impl Workers {
    /// `memory`: what the app has in all, 0 if there is no limit.
    pub fn new(host: MakeHost, memory: usize) -> Workers {
        set_memory_guard(thread_memory, EXTENSION_GROWTH, extension_most(memory));
        Workers(Arc::new(Shared { state: Mutex::default(), host }))
    }

    /// Makes an extension known, or replaces it: a new version, or other settings. An open one is closed once it is done.
    pub fn install(&self, package: &str, file: PathBuf, key: String, preferences: String) {
        let mut state = lock(&self.0.state);
        state.open.remove(package);
        state.installed.insert(package.into(), Installed { file, key, preferences });
    }

    /// Later openings get these settings. The open one has them already.
    pub fn keep_preferences(&self, package: &str, preferences: String) {
        if let Some(known) = lock(&self.0.state).installed.get_mut(package) {
            known.preferences = preferences;
        }
    }

    pub fn preferences(&self, package: &str) -> String {
        lock(&self.0.state).installed.get(package).map(|i| i.preferences.clone()).unwrap_or_default()
    }

    /// Each is opened anew for its next job.
    pub fn open_anew(&self) {
        lock(&self.0.state).open.clear();
    }

    pub fn remove(&self, package: &str) {
        let mut state = lock(&self.0.state);
        state.open.remove(package);
        state.installed.remove(package);
    }

    /// Runs `work` on the extension's thread, after what it was given before. A stopped job is dropped without running.
    pub fn run(&self, package: &str, stop: Stop, work: impl FnOnce(Result<&Extension, &Error>) + Send + 'static) {
        let job = Job { stop, work: Box::new(work) };
        let mut state = lock(&self.0.state);
        if state.closing {
            return;
        }
        if !state.installed.contains_key(package) {
            drop(state);
            (job.work)(Err(&Error::new("not_installed", package)));
            return;
        }
        state.waiting.push_back((package.into(), job));
        let refused = self.hand_out(&mut state);
        drop(state);
        answer(refused);
    }

    /// Gives waiting jobs to their extensions, as far as there is room. Returns those whose extension could not start: they
    /// must hear it, but only after the lock is free, because they may give new jobs.
    #[must_use]
    fn hand_out(&self, state: &mut State) -> Vec<(Job, Error)> {
        let mut refused = Vec::new();
        let mut still_waiting = VecDeque::new();
        while let Some((package, job)) = state.waiting.pop_front() {
            if job.stop.load(Ordering::Relaxed) {
                continue;
            }
            if !state.open.contains_key(&package) {
                if state.open.len() >= OPEN_EXTENSIONS {
                    let idle = state.open.iter().filter(|(_, o)| o.busy == 0).min_by_key(|(_, o)| o.used);
                    let Some(name) = idle.map(|(name, _)| name.clone()) else {
                        still_waiting.push_back((package, job));
                        continue;
                    };
                    // Its thread ends when nobody can give it jobs.
                    state.open.remove(&name);
                }
                if let Err(e) = self.open(state, &package) {
                    refused.push((job, e));
                    continue;
                }
            }
            state.count += 1;
            let count = state.count;
            if let Some(open) = state.open.get_mut(&package) {
                open.busy += 1;
                open.used = count;
                let _ = open.jobs.send(job);
            }
        }
        state.waiting = still_waiting;
        refused
    }

    fn open(&self, state: &mut State, package: &str) -> Result<(), Error> {
        let installed = state.installed.get(package).cloned().ok_or_else(|| Error::new("not_installed", package))?;
        let (jobs, inbox) = channel::<Job>();
        state.count += 1;
        let number = state.count;
        let (this, name) = (self.clone(), package.to_string());
        let thread = std::thread::Builder::new().name("extension".into()).stack_size(EXTENSION_STACK).spawn(move || {
            set_host(Box::new(Counted((this.0.host)())));
            let extension = std::fs::read(&installed.file)
                .map_err(|e| Error::new("file", e.to_string()))
                .and_then(|apk| match signer(&apk) {
                    Ok(key) if key == installed.key => Ok(apk),
                    // Someone changed the file on the card after it was installed.
                    other => Err(Error::new("signature", format!("{other:?}"))),
                })
                .and_then(|apk| Extension::open_with(&apk, &user_agent(), &installed.preferences));
            match &extension {
                Ok(_) => log::line(&format!("opened {}", log::named(&name))),
                Err(e) => log::line(&format!("could not open {}: {}", log::named(&name), if log::named(&name) == log::HIDDEN { log::HIDDEN.into() } else { e.to_string() })),
            }
            for job in inbox {
                if !job.stop.load(Ordering::Relaxed) {
                    stop_with(Some(job.stop.clone()));
                    let started = Instant::now();
                    (spent(), paused());
                    (job.work)(extension.as_ref());
                    stop_with(None);
                    // Mostly a slow site. In an emulator, or on a console that is too slow, the extension itself.
                    if started.elapsed() > SLOW {
                        log::line(&format!("slow: {} worked for {} s", log::named(&name), started.elapsed().as_secs()));
                    }
                }
                this.finished(&name, number, extension.is_err());
            }
            drop(extension);
            log::line(&format!("closed {}", log::named(&name)));
            give_back();
        });
        // Joined, not only forgotten: the Switch gives a thread's memory back only then.
        let (ended, running): (Vec<_>, Vec<_>) = std::mem::take(&mut state.threads).into_iter().partition(|t| t.is_finished());
        state.threads = running;
        for thread in ended {
            let _ = thread.join();
        }
        match thread {
            Ok(thread) => {
                state.threads.push(thread);
                state.open.insert(package.into(), Open { jobs, busy: 0, used: number, number });
                Ok(())
            }
            Err(e) => {
                log::line(&format!("could not start a thread: {e}"));
                Err(Error::new("no_thread", e.to_string()))
            }
        }
    }

    fn finished(&self, package: &str, number: u64, failed: bool) {
        let mut state = lock(&self.0.state);
        // The name may belong to a newer opening by now.
        if let Some(open) = state.open.get_mut(package).filter(|o| o.number == number) {
            open.busy -= 1;
            // So that the next try opens it again.
            if failed && open.busy == 0 {
                state.open.remove(package);
            }
        }
        let refused = self.hand_out(&mut state);
        drop(state);
        answer(refused);
    }

    /// Waits until every thread has ended. The jobs must have been stopped before.
    pub fn close(&self) {
        let threads = {
            let mut state = lock(&self.0.state);
            state.closing = true;
            state.waiting.clear();
            state.open.clear();
            std::mem::take(&mut state.threads)
        };
        for thread in threads {
            let _ = thread.join();
        }
    }
}

fn answer(refused: Vec<(Job, Error)>) {
    for (job, error) in refused {
        (job.work)(Err(&error));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::TestSites;
    use asobi_engine::{Host, HttpRequest, HttpResponse, PreferenceKind};
    use serde_json::json;
    use std::path::Path;
    use std::sync::mpsc::{Receiver, RecvTimeoutError};

    const FOUR: [&str; 4] =
        ["en.mangapill-v1.6.1", "en.mangasushi-v1.6.72", "all.mangadex-v1.6.9", "ja.shonenjumpplus-v1.6.3"];

    fn file(name: &str) -> PathBuf {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        std::fs::read_dir(folder)
            .expect("run tools/fetch-fixtures.sh first")
            .map(|e| e.unwrap().path())
            .find(|p| p.to_string_lossy().contains(name))
            .unwrap()
    }

    fn install(w: &Workers, package: &str, name: &str, preferences: String) {
        let key = signer(&std::fs::read(file(name)).unwrap()).unwrap();
        w.install(package, file(name), key, preferences);
    }

    fn workers(host: impl Fn() -> Box<dyn Host> + Send + Sync + 'static) -> Workers {
        let w = Workers::new(Arc::new(host), 0);
        for name in FOUR {
            install(&w, name, name, "{}".into());
        }
        w
    }

    /// Asks for the list of popular titles.
    fn popular(w: &Workers, name: &str, stop: &Stop) -> Receiver<Result<usize, Error>> {
        let (tell, told) = channel();
        w.run(name, stop.clone(), move |e| {
            let result = e.map_err(Error::clone).and_then(|e| e.popular(e.sources()?[0].id, 1)).map(|l| l.manga.len());
            let _ = tell.send(result);
        });
        told
    }

    /// One site never answers. It gives up only when it is told to stop.
    struct Stuck;
    impl Host for Stuck {
        fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
            if r.url.contains("mangapill") {
                while !crate::network::stopped() {
                    std::thread::sleep(Duration::from_millis(5));
                }
                return Err("cancelled: ".into());
            }
            TestSites::default().http(r)
        }
    }

    #[test]
    fn a_site_that_never_answers_delays_nobody() {
        let w = workers(|| Box::new(Stuck));
        let (stuck, free) = (Stop::default(), Stop::default());
        let slow = popular(&w, FOUR[0], &stuck);
        let behind = popular(&w, FOUR[0], &stuck);
        for name in &FOUR[1..] {
            assert!(popular(&w, name, &free).recv_timeout(Duration::from_secs(20)).unwrap().unwrap() > 0, "{name}");
        }
        assert_eq!(slow.try_recv().unwrap_err(), std::sync::mpsc::TryRecvError::Empty);
        let started = Instant::now();
        stuck.store(true, Ordering::Relaxed);
        let error = slow.recv_timeout(Duration::from_secs(5)).unwrap().unwrap_err();
        assert!(started.elapsed() < Duration::from_millis(100), "{:?}", started.elapsed());
        assert!(error.network.is_some_and(|n| n.starts_with("cancelled")), "{}", error.message);
        let end = behind.recv_timeout(Duration::from_secs(5)).unwrap_err();
        assert_eq!(end, RecvTimeoutError::Disconnected, "dropped, not run");
        w.close();
    }

    #[test]
    fn at_most_four_are_open() {
        let w = workers(|| Box::<TestSites>::default());
        install(&w, "fifth", FOUR[0], "{}".into());
        let stop = Stop::default();
        let mut all: Vec<_> = (0..3).flat_map(|_| FOUR.iter().chain(&["fifth"])).map(|n| popular(&w, n, &stop)).collect();
        for told in all.drain(..) {
            assert!(lock(&w.0.state).open.len() <= OPEN_EXTENSIONS);
            assert!(told.recv_timeout(Duration::from_secs(60)).unwrap().unwrap() > 0);
        }
        w.remove(FOUR[1]);
        let gone = popular(&w, FOUR[1], &stop).recv().unwrap().unwrap_err();
        assert_eq!(gone.kind, "not_installed");
        w.close();
        assert!(popular(&w, FOUR[0], &stop).recv().is_err(), "closed");
    }

    /// Answers only when it may.
    struct Held(Stop);
    impl Host for Held {
        fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
            while !self.0.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(5));
            }
            TestSites::default().http(r)
        }
    }

    #[test]
    fn a_job_that_waited_for_a_removed_extension_hears_it() {
        let go = Stop::default();
        let held = go.clone();
        let w = workers(move || Box::new(Held(held.clone())));
        install(&w, "fifth", FOUR[0], "{}".into());
        let stop = Stop::default();
        let busy: Vec<_> = FOUR.iter().map(|n| popular(&w, n, &stop)).collect();
        let waiting = popular(&w, "fifth", &stop);
        w.remove("fifth");
        go.store(true, Ordering::Relaxed);
        assert_eq!(waiting.recv_timeout(Duration::from_secs(60)).unwrap().unwrap_err().kind, "not_installed");
        for told in busy {
            assert!(told.recv_timeout(Duration::from_secs(60)).unwrap().unwrap() > 0);
        }
        w.close();
    }

    #[test]
    fn a_broken_file_is_an_error_each_time() {
        let w = Workers::new(Arc::new(|| Box::<TestSites>::default()), 0);
        w.install("x", "/nowhere".into(), String::new(), "{}".into());
        w.install("y", file(FOUR[0]), "someone else's".into(), "{}".into());
        for _ in 0..2 {
            for (name, kind) in [("x", "file"), ("y", "signature")] {
                assert_eq!(popular(&w, name, &Stop::default()).recv().unwrap().unwrap_err().kind, kind);
            }
        }
        w.close();
    }

    #[test]
    fn settings_reach_the_extension_and_outlive_it() {
        let w = workers(|| Box::<TestSites>::default());
        let ask = |change: bool| {
            let (tell, told) = channel();
            w.run(FOUR[2], Stop::default(), move |e| {
                let e = e.unwrap();
                let source = e.sources().unwrap().into_iter().find(|s| s.lang == "en").unwrap();
                assert!(source.configurable);
                if change {
                    e.set_preference(source.id, "dataSaverV5_en", &json!(true)).unwrap();
                    e.set_preference(source.id, "thumbnailQuality_en", &json!(".256.jpg")).unwrap();
                }
                let _ = tell.send((e.preferences(source.id).unwrap(), e.preferences_to_keep().unwrap()));
            });
            let (list, kept) = told.recv_timeout(Duration::from_secs(20)).unwrap();
            let value = |key: &str| {
                let p = list.iter().find(|p| p.key == key).unwrap();
                (p.kind, p.value.clone(), p.entries.len())
            };
            (value("dataSaverV5_en"), value("thumbnailQuality_en"), kept)
        };
        let (switch, list, _) = ask(false);
        assert_eq!((switch, list), ((PreferenceKind::Switch, json!(false), 0), (PreferenceKind::List, json!(""), 3)));
        let kept = ask(true).2;
        // As after a restart.
        install(&w, FOUR[2], FOUR[2], kept);
        let (switch, list, _) = ask(false);
        assert_eq!((switch.1, list.1), (json!(true), json!(".256.jpg")));
        w.close();
    }
}
