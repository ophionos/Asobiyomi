//! Threads for what waits without needing an extension: covers, stores, and the SD card.

use crate::limits::{POOL_STACK, POOL_THREADS};
use crate::network::{stop_with, MakeHost, Stop};
use crate::{lock, log};
use asobi_engine::{give_back, Host};
use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

type Work = Box<dyn FnOnce(&mut dyn Host) + Send>;

#[derive(Default)]
struct State {
    jobs: VecDeque<(Stop, Work)>,
    closing: bool,
}

#[derive(Clone)]
pub struct Pool {
    shared: Arc<(Mutex<State>, Condvar)>,
    threads: Arc<Mutex<Vec<JoinHandle<()>>>>,
}

impl Pool {
    pub fn new(host: &MakeHost) -> Pool {
        let shared: Arc<(Mutex<State>, Condvar)> = Arc::default();
        let start = |_| {
            let (shared, host) = (shared.clone(), host.clone());
            std::thread::Builder::new().name("pool".into()).stack_size(POOL_STACK).spawn(move || {
                let mut host = host();
                while let Some((stop, work)) = next(&shared) {
                    if !stop.load(Ordering::Relaxed) {
                        stop_with(Some(stop));
                        work(host.as_mut());
                        stop_with(None);
                    }
                }
                give_back();
            })
        };
        let threads: Vec<_> = (0..POOL_THREADS).filter_map(|n| start(n).ok()).collect();
        if threads.len() < POOL_THREADS {
            log::line(&format!("only {} threads in the pool", threads.len()));
        }
        Pool { shared, threads: Arc::new(Mutex::new(threads)) }
    }

    /// A stopped job is dropped without running.
    pub fn run(&self, stop: Stop, work: impl FnOnce(&mut dyn Host) + Send + 'static) {
        let mut state = lock(&self.shared.0);
        if !state.closing {
            state.jobs.push_back((stop, Box::new(work)));
            self.shared.1.notify_one();
        }
    }

    /// Finishes what was given: it may be a file that is half written. What waits for the network must have been stopped before.
    pub fn close(&self) {
        lock(&self.shared.0).closing = true;
        self.shared.1.notify_all();
        for thread in std::mem::take(&mut *lock(&self.threads)) {
            let _ = thread.join();
        }
    }
}

fn next(shared: &(Mutex<State>, Condvar)) -> Option<(Stop, Work)> {
    let mut state = lock(&shared.0);
    loop {
        if let Some(job) = state.jobs.pop_front() {
            return Some(job);
        }
        if state.closing {
            return None;
        }
        state = shared.1.wait(state).unwrap_or_else(|e| e.into_inner());
    }
}
