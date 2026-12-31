//! A page for a phone in the same Wi-Fi, to log in somewhere: a long login can't be typed with a controller. The page leads to the
//! service, whose own page asks for the password, and takes what the service shows afterwards.
//!
//! Its address has a number of six digits that is another one each time, so that nobody else in the network finds it. It gives
//! nothing away: it only takes. What is sent to it crosses the Wi-Fi without a lock, as the console has no certificate.

use crate::limits::DOOR_STACK;
use crate::{log, Fail, Reply};
use serde_json::{json, Value};
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

/// Easy to type, and used by nothing else on a console. On a PC any free one: several tests run at once.
const PORT: u16 = if cfg!(target_os = "horizon") { 8129 } else { 0 };

pub(crate) struct Door {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Door {
    /// Stays open until this is dropped or the request is cancelled.
    pub fn open(
        address: [u8; 4],
        link: &str,
        words: &Value,
        reply: Arc<Reply>,
        mut pasted: impl FnMut(String) + Send + 'static,
    ) -> Result<Door, Fail> {
        let fail = |detail: String| Fail { code: "no_door".into(), detail };
        let mut door = asobi_net::Door::open(address, PORT).map_err(fail)?;
        // The standard library starts each of these with a number from the system's random source.
        let code = format!("{:06}", std::hash::RandomState::new().build_hasher().finish() % 1_000_000);
        let [a, b, c, d] = address;
        let place = format!("{a}.{b}.{c}.{d}:{}/{code}", door.port);
        let word = |name: &str| escaped(words[name].as_str().unwrap_or_default());
        let form = page(
            &word("title"),
            &format!(
                "<p>1. <a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">{}</a></p><form method=\"post\" action=\"/{code}\">\
                 <label>2. {}<br><textarea name=\"login\" rows=\"5\" autocomplete=\"off\" autocapitalize=\"off\" spellcheck=\"false\">\
                 </textarea></label><br><button>{}</button></form>",
                escaped(link),
                word("open"),
                word("paste"),
                word("button")
            ),
        );
        let sent = page(&word("title"), &format!("<p>{}</p>", word("sent")));
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let path = format!("/{code}");
        let run = move || {
            reply.send("door", json!({ "address": place }));
            while !stopped.load(Ordering::Relaxed) && !reply.cancelled() {
                let looked = door.look(|request| {
                    let mut first = request.split(' ');
                    let (method, asked) = (first.next().unwrap_or_default(), first.next().unwrap_or_default());
                    if asked.trim_end_matches('/') != path {
                        return answer("404 Not Found", "");
                    }
                    let body = request.split_once("\r\n\r\n").map_or("", |(_, body)| body);
                    match body.strip_prefix("login=").map(decoded) {
                        Some(login) if method == "POST" && !login.trim().is_empty() => {
                            pasted(login);
                            answer("200 OK", &sent)
                        }
                        _ => answer("200 OK", &form),
                    }
                });
                if looked.is_err() {
                    log::line("the page for a phone was closed by the system");
                    reply.error("no_door");
                    break;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            drop((door, reply, pasted, form, sent));
            asobi_engine::give_back();
        };
        let thread = std::thread::Builder::new().name("door".into()).stack_size(DOOR_STACK).spawn(run);
        thread.map(|thread| Door { stop, thread: Some(thread) }).map_err(|e| Fail { code: "no_thread".into(), detail: e.to_string() })
    }

    /// Without waiting for it: a phone may be slow to read its last answer.
    pub fn end(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.end();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn page(title: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{title}</title>\
         <style>body{{font:18px sans-serif;margin:24px auto;padding:0 16px;max-width:560px}}textarea{{width:100%;box-sizing:border-box;\
         font-size:16px;margin:8px 0}}a{{font-weight:bold}}button{{font-size:18px;padding:12px 24px}}</style></head><body><h1>{title}</h1>\
         {body}</body></html>"
    )
}

fn answer(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// What a form sends: a plus is a space, and %2B a plus.
fn decoded(text: &str) -> String {
    let mut bytes = text.bytes();
    let mut out = Vec::with_capacity(text.len());
    while let Some(b) = bytes.next() {
        out.push(match b {
            b'+' => b' ',
            b'%' => {
                let hex = |b: Option<u8>| b.and_then(|b| (b as char).to_digit(16)).unwrap_or(0) as u8;
                let high = hex(bytes.next());
                high << 4 | hex(bytes.next())
            }
            b => b,
        });
    }
    String::from_utf8_lossy(&out).into_owned()
}
