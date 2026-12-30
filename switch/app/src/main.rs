//! Asobiyomi's stage 1 test app (docs/PLAN.md): runs the Mihon extensions on the SD card, from opening the APK to a
//! page image, and logs how long each step takes and how much memory is in use.

#[cfg(not(target_os = "horizon"))]
compile_error!("this app is for the Switch: run switch/build.sh");

mod nx;

use asobi_engine::{run_flow, set_host, set_memory_guard, Extension, Host, HttpRequest, HttpResponse};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

const DIR: &str = "sdmc:/switch/asobiyomi";
const USER_AGENT: &str =
    "Mozilla/5.0 (Linux; Android 14; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36";
const MB: usize = 1 << 20;
/// dexvm cleans up between operations once the app uses more than this.
const MEMORY_GUARD: usize = 64 * MB;
/// dexvm calls itself deeply; the main thread's stack may be too small.
const STACK: usize = 16 * MB;

static LOG: Mutex<Option<File>> = Mutex::new(None);

/// One line to the screen and to log.txt, written out at once so that a crash doesn't lose it.
fn log(line: &str) {
    println!("{line}");
    if let Some(f) = LOG.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let _ = writeln!(f, "{line}");
        let _ = f.flush();
    }
    nx::draw();
}

/// Answers from asobi-testsites, so the engine can be tested without a network (an emulator, for example).
struct Offline;
impl Host for Offline {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        Ok(match asobi_testsites::answer(&r.url, r.body.as_deref().unwrap_or_default()) {
            Some((body, kind)) => HttpResponse {
                status: 200,
                headers: vec![("content-type".into(), kind.into())],
                body: body.to_vec(),
                final_url: r.url.clone(),
            },
            None => HttpResponse { status: 404, final_url: r.url.clone(), ..Default::default() },
        })
    }
}

fn extensions() -> Vec<PathBuf> {
    let mut found: Vec<_> = fs::read_dir(format!("{DIR}/extensions"))
        .map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).collect())
        .unwrap_or_default();
    found.retain(|p: &PathBuf| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("apk")));
    found.sort();
    found
}

fn run_all(live: bool) {
    let list = extensions();
    if list.is_empty() {
        log(&format!("No .apk files in {DIR}/extensions"));
        return;
    }
    let mut passed = 0;
    for path in &list {
        let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        log(&format!("\n== {name}"));
        set_host(if live { Box::new(nx::Network) } else { Box::new(Offline) });
        let result = fs::read(path).map_err(|e| e.to_string()).and_then(|apk| {
            run_flow(&apk, "en", USER_AGENT, |s| {
                log(&format!("{:8} {:6} ms  {:4} MB  {}", s.name, s.ms, nx::heap_used() / MB, s.detail));
            })
            .map_err(|e| e.to_string())
        });
        match result {
            Ok(flow) => {
                passed += 1;
                let kind = if flow.image.bytes.starts_with(b"\x89PNG") { "png" } else { "jpg" };
                let _ = fs::write(format!("{DIR}/out/{name}.{kind}"), &flow.image.bytes);
                log("OK");
            }
            Err(e) => log(&format!("FAILED {e}")),
        }
    }
    log(&format!("\n{passed} of {} passed. Images are in {DIR}/out", list.len()));
}

/// 200 scrambled pages, the hardest case for memory. Always on the made-up site.
fn endurance() {
    let Some(path) = extensions().into_iter().find(|p| p.to_string_lossy().contains("shonenjumpplus")) else {
        log("This needs the Shonen Jump+ extension on the SD card");
        return;
    };
    set_host(Box::new(Offline));
    let work = || -> Result<(), String> {
        let text = |e: asobi_engine::Error| e.to_string();
        let apk = fs::read(&path).map_err(|e| e.to_string())?;
        let ext = Extension::open(&apk, USER_AGENT).map_err(text)?;
        let source = ext.sources().map_err(text)?.into_iter().next().ok_or("no source")?;
        let manga = ext.popular(&source, 1).map_err(text)?.manga.into_iter().next().ok_or("no manga")?;
        let chapter = ext.update(&source, &manga).map_err(text)?.1.into_iter().next().ok_or("no chapter")?;
        let pages = ext.pages(&source, &chapter).map_err(text)?;
        let (started, mut most) = (Instant::now(), 0);
        for (i, page) in pages.iter().cycle().take(200).enumerate() {
            ext.image(&source, page).map_err(text)?;
            most = most.max(nx::heap_used());
            if (i + 1) % 20 == 0 {
                let each = started.elapsed().as_millis() / (i as u128 + 1);
                log(&format!("{:3} pages  {each} ms each  {} MB now, {} MB at most", i + 1, nx::heap_used() / MB, most / MB));
            }
        }
        Ok(())
    };
    log("\n== Endurance: 200 scrambled pages");
    log(&work().map_or_else(|e| format!("FAILED {e}"), |()| "OK".into()));
}

/// Runs `work` on a thread with a large stack and waits for it.
fn on_large_stack(work: impl FnOnce() + Send + 'static) {
    match std::thread::Builder::new().stack_size(STACK).spawn(work) {
        Ok(t) => drop(t.join()),
        Err(e) => log(&format!("could not start a thread: {e}")),
    }
}

fn main() {
    let system = nx::System::start();
    let _ = fs::create_dir_all(format!("{DIR}/extensions"));
    let _ = fs::create_dir_all(format!("{DIR}/out"));
    *LOG.lock().unwrap() = OpenOptions::new().create(true).append(true).open(format!("{DIR}/log.txt")).ok();
    std::panic::set_hook(Box::new(|info| log(&format!("PANIC {info}"))));
    set_memory_guard(nx::heap_used, MEMORY_GUARD);

    log(&format!("\nAsobiyomi test {}", env!("CARGO_PKG_VERSION")));
    log(&format!(
        "{} MB heap ({}), network {}, {} extensions",
        nx::heap_total() / MB,
        if nx::full_memory() { "full memory" } else { "Album: hold R on a game instead" },
        if system.network { "ready" } else { "not available" },
        extensions().len(),
    ));

    // For emulators and scripts: a file named "autorun" runs the offline tests and closes the app.
    if fs::metadata(format!("{DIR}/autorun")).is_ok() {
        on_large_stack(|| {
            run_all(false);
            endurance();
        });
        log("autorun finished");
        return;
    }
    loop {
        log("\nA  real sites    X  offline test    Y  endurance    +  quit");
        match system.wait_button() {
            Some('a') => on_large_stack(|| run_all(true)),
            Some('x') => on_large_stack(|| run_all(false)),
            Some('y') => on_large_stack(endurance),
            _ => break,
        }
    }
}
