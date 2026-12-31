//! Opens every extension of a store, or of a folder of .apk files, and tells what fails and why:
//! `cargo run --release -p asobi-core --example survey -- address-or-folder [result.md]`.
//! A store's files are kept in the folder `survey/`, which git ignores, so a second run downloads only what is new.
//! No site is asked for anything: requests of extensions are answered with an empty page. Each extension runs in its own process,
//! because one that runs away or crashes must not end the survey.

use asobi_core::Fail;
use asobi_core::stores;
use asobi_engine::{set_host, Extension, Host, HttpRequest, HttpResponse};
use asobi_net::{Client, Request};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SECONDS: u64 = 60;

struct EmptyPages;
impl Host for EmptyPages {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        let headers = vec![("content-type".into(), "text/html".into())];
        Ok(HttpResponse { status: 200, headers, body: b"<html><body></body></html>".to_vec(), final_url: r.url.clone() })
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--one", file] => one(Path::new(file)),
        [from] => all(from, None),
        [from, result] => all(from, Some(result)),
        _ => eprintln!("survey address-or-folder [result.md]"),
    }
}

/// Prints a line `step<tab>cause` for each step of one extension that fails, and `mentions<tab>format`.
fn one(file: &Path) {
    let apk = std::fs::read(file).unwrap();
    for format in formats(&apk) {
        println!("mentions\t{format}");
    }
    let work = move || {
        set_host(Box::new(EmptyPages));
        let told = |step: &str, e: asobi_engine::Error| println!("{step}\t{}: {}", e.kind, short(&e.message));
        let e = match Extension::open(&apk, "Mozilla/5.0") {
            Ok(e) => e,
            Err(e) => return told("open", e),
        };
        let sources = match e.sources() {
            Ok(s) => s,
            Err(e) => return told("sources", e),
        };
        let Some(source) = sources.first() else { return println!("sources\tnone") };
        if let Err(e) = e.filters(source.id) {
            told("filters", e);
        }
        if let Err(e) = e.preferences(source.id) {
            told("settings", e);
        }
        // An empty page has nothing to read, so an exception of the extension's own is expected. What the engine lacks is not.
        for (step, result) in [("popular", e.popular(source.id, 1)), ("search", e.search(source.id, "a", &serde_json::json!([]), 1))] {
            if let Err(e) = result {
                if e.kind != "java" || e.message.contains("Unsupported") || e.message.contains("NoSuchMethod") || e.message.contains("NoClassDef") {
                    told(step, e);
                }
            }
        }
    };
    std::thread::Builder::new().stack_size(16 << 20).spawn(work).unwrap().join().unwrap();
    println!("end\t");
}

/// Image formats our app has no decoder for (W210) that the extension's code names, other than as `image/avif`: every extension
/// has that in the list of what a browser accepts.
fn formats(apk: &[u8]) -> Vec<&'static str> {
    let mut code = Vec::new();
    if let Ok(mut zip) = zip::ZipArchive::new(std::io::Cursor::new(apk)) {
        for i in 0..zip.len() {
            let Ok(file) = zip.by_index(i) else { continue };
            if file.name().ends_with(".dex") {
                let _ = file.take(64 << 20).read_to_end(&mut code);
            }
        }
    }
    code.make_ascii_lowercase();
    let has = |word: &[u8]| (6..code.len().saturating_sub(word.len())).any(|i| code[i..].starts_with(word) && &code[i - 6..i] != b"image/");
    [("AVIF", has(b"avif")), ("JPEG XL", has(b"jxl"))].into_iter().filter(|(_, yes)| *yes).map(|(name, _)| name).collect()
}

/// The first line, without what differs from one extension to the next.
fn short(message: &str) -> String {
    message.lines().next().unwrap_or_default().chars().take(140).collect::<String>().replace('|', "/").replace('\t', " ")
}

fn all(from: &str, result: Option<&str>) {
    let files = if Path::new(from).is_dir() { apks(Path::new(from)) } else { download(from) };
    let total = files.len();
    let queue = Mutex::new(files);
    // (step, cause) -> the extensions
    let causes: Mutex<BTreeMap<(String, String), Vec<String>>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
            scope.spawn(|| loop {
                let Some(file) = queue.lock().unwrap().pop() else { return };
                let name = file.file_stem().unwrap().to_string_lossy().into_owned();
                for (step, cause) in ask(&file) {
                    causes.lock().unwrap().entry((step, cause)).or_default().push(name.clone());
                }
            });
        }
    });
    let mut causes: Vec<_> = causes.into_inner().unwrap().into_iter().collect();
    causes.sort_by_key(|(_, names)| std::cmp::Reverse(names.len()));
    let (mentions, failures): (Vec<_>, Vec<_>) = causes.into_iter().partition(|((step, _), _)| step == "mentions");
    let broken: std::collections::BTreeSet<_> = failures.iter().flat_map(|(_, names)| names).collect();
    let mut text = format!("{} of {total} extensions did everything asked of them.\n", total - broken.len());
    for ((_, format), names) in &mentions {
        text += &format!("{} mention {format}.\n", names.len());
    }
    text += "\n| Extensions | Step | Cause | For example |\n|---|---|---|---|\n";
    for ((step, cause), names) in &failures {
        text += &format!("| {} | {step} | {cause} | {} |\n", names.len(), names[0]);
    }
    println!("{text}");
    if let Some(path) = result {
        std::fs::write(path, text).unwrap();
    }
}

fn ask(file: &Path) -> Vec<(String, String)> {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .arg("--one")
        .arg(file)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut out = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = out.read_to_string(&mut text);
        text
    });
    let end = Instant::now() + Duration::from_secs(SECONDS);
    let mut late = false;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > end {
            late = true;
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let text = reader.join().unwrap();
    let mut told: Vec<_> = text.lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).collect();
    match told.pop_if(|(step, _)| step == "end") {
        Some(_) => {}
        None if late => told.push(("any".into(), format!("not done after {SECONDS} s"))),
        None => told.push(("any".into(), "the engine crashed".into())),
    }
    told
}

fn apks(folder: &Path) -> Vec<PathBuf> {
    let files = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path());
    files.filter(|p| p.extension().is_some_and(|e| e == "apk")).collect()
}

fn download(address: &str) -> Vec<PathBuf> {
    let folder = Path::new("survey");
    std::fs::create_dir_all(folder).unwrap();
    let mut client = Client::default();
    let mut fetch = |url: &str| {
        let answer = client.fetch(&Request::get(url), &|| false).map_err(|e| Fail::from(format!("{e:?}").as_str()))?;
        if answer.status == 200 { Ok(answer.body) } else { Err(format!("status {}", answer.status).as_str().into()) }
    };
    let store = stores::find(address, &mut fetch).expect("this is not a store");
    let offers = stores::offers(&store, &mut fetch).expect("its list can't be read");
    let mut files = Vec::new();
    for offer in &offers {
        let file = folder.join(format!("{}-{}.apk", offer.package, offer.version_code));
        if !file.exists() {
            match fetch(&offer.apk) {
                Ok(bytes) => std::fs::write(&file, bytes).unwrap(),
                Err(e) => {
                    println!("{} not downloaded: {}", offer.package, e.code);
                    continue;
                }
            }
        }
        files.push(file);
    }
    files
}
