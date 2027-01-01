//! Chromium NX (#156): a whole Chromium as a homebrew program of its own, for pages that need a real browser.
//! <https://github.com/shodowlo/chromium-nx>. What is said about it here was read in the source of its version 0.2.0.
//!
//! | Request | Event |
//! |---|---|
//! | `chromium` with `source`, `manga` or `chapter`, and `keep` | `done`: when Chromium NX starts next, it opens that page. With `keep`, a login there is taken over afterwards |
//! | `chromium_login` | `chromium_login` with `cookies`: how many were taken over. Asked when the app starts |
//!
//! Nothing here writes an address or a cookie to the log.

use crate::app::{read_json, replace_file, App};
use crate::login::split;
use crate::{log, Fail, Reply};
use aes::cipher::{BlockCipherDecrypt, KeyInit};
use asobi_db::{chromium_cookies, StoredCookie};
use ext4_view::Ext4;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const PROGRAM: &str = "chromium-nx.nro";
/// The system that Chromium runs in. Chromium NX downloads it when it is started for the first time.
const SYSTEM: &str = "chromium-full.ext4";
/// The line that tells Chromium NX what to run. It reads and deletes the file when it starts.
const LAUNCH: &str = "launch.txt";
/// The disk with Chromium's own files.
const PROFILE: &str = "profile.ext4";
/// In our folder: the address of the site whose login is wanted back.
const WANTED: &str = "chromium.json";
/// Chromium NX reads no longer line.
const LONGEST: usize = 4000;

impl App {
    /// Beside our own folder, on the console `/switch/chromium-nx`. Tests have theirs inside.
    fn chromium(&self) -> PathBuf {
        let test = self.dir.join("test-sites");
        if test.exists() { test.join("chromium-nx") } else { self.dir.with_file_name("chromium-nx") }
    }

    pub(crate) fn has_chromium(&self) -> bool {
        let folder = self.chromium();
        folder.join(PROGRAM).exists() && folder.join(SYSTEM).exists()
    }

    pub(crate) fn chromium_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        match name {
            "chromium" => {
                let keep = r["keep"] == true;
                self.find_page(reply, r, move |app, reply, page| {
                    let (folder, wanted) = (app.chromium(), app.dir.join(WANTED));
                    app.pool.run(reply.stop.clone(), move |_| match hand_over(&folder, &page.address, &wanted, keep) {
                        Ok(()) => {
                            log::line("chromium: a page is ready");
                            reply.send("done", json!({}));
                        }
                        Err(fail) => {
                            log::line(&format!("chromium: no page: {} {}", fail.code, fail.detail));
                            reply.fail(&fail);
                        }
                    });
                });
            }
            "chromium_login" => {
                let (folder, wanted, back) = (self.chromium(), self.dir.join(WANTED), self.back.clone());
                // Until Chromium NX has read the page, it hasn't been started.
                if !wanted.exists() || folder.join(LAUNCH).exists() {
                    reply.send("chromium_login", json!({ "cookies": 0 }));
                    return None;
                }
                self.pool.run(reply.stop.clone(), move |_| {
                    let site = read_json(&wanted)["site"].as_str().unwrap_or_default().to_string();
                    let found = take_over(&folder.join(PROFILE), &site);
                    // Once: a file that can't be read today can't be read tomorrow.
                    let _ = std::fs::remove_file(&wanted);
                    match &found {
                        Ok(count) => log::line(&format!("chromium: {count} cookies taken over")),
                        Err(e) => log::line(&format!("chromium: no cookies: {e}")),
                    }
                    back.run(move |app| {
                        app.save_cookies();
                        reply.send("chromium_login", json!({ "cookies": found.unwrap_or_default() }));
                    });
                });
            }
            _ => return Some(reply),
        }
        None
    }
}

fn hand_over(folder: &Path, address: &str, wanted: &Path, keep: bool) -> Result<(), Fail> {
    let address = address.replace(' ', "%20");
    let storage = |e: std::io::Error| Fail { code: "storage".into(), detail: e.to_string() };
    let command = command(std::fs::File::open(folder.join(PROGRAM)).map_err(storage)?).map_err(storage)?;
    // Its words are parted by spaces, and its last one is the page.
    let line = command.and_then(|c| Some(format!("{} {address}", c.trim_end().rsplit_once(' ').filter(|(_, page)| split(page).is_some())?.0)));
    let Some(line) = line.filter(|line| line.len() < LONGEST && !line.contains(char::is_control)) else {
        return Err(Fail::new("chromium"));
    };
    if keep {
        replace_file(wanted, json!({ "site": address }).to_string().as_bytes()).map_err(storage)?;
    }
    std::fs::write(folder.join(LAUNCH), line + "\n").map_err(storage)
}

/// The line that Chromium NX uses when nobody gives it another one, from the program itself: each version may have its own.
fn command(mut program: impl Read) -> std::io::Result<Option<String>> {
    let mark = format!("@{SYSTEM} ");
    let mut seen: Vec<u8> = Vec::new();
    loop {
        let before = seen.len();
        (&mut program).take(1 << 20).read_to_end(&mut seen)?;
        let over = seen.len() == before;
        if let Some(at) = seen.windows(mark.len()).position(|w| w == mark.as_bytes()) {
            let start = seen[..at].iter().rposition(|b| *b == 0).map_or(0, |i| i + 1);
            match seen[at..].iter().position(|b| *b == 0) {
                Some(end) => return Ok(String::from_utf8(seen[start..at + end].to_vec()).ok()),
                None if over => return Ok(None),
                None => continue,
            }
        }
        if over {
            return Ok(None);
        }
        // Its beginning may be in this part, and its mark in the next one.
        seen.drain(..seen.len().saturating_sub(LONGEST));
    }
}

/// Puts the cookies of a site into the app's own, where its extensions find them.
fn take_over(profile: &Path, site: &str) -> Result<usize, String> {
    let (origin, _) = split(site).ok_or("no site")?;
    let host = origin.split("://").nth(1).unwrap_or_default().split(':').next().unwrap_or_default();
    let disk = Ext4::load_from_path(profile).map_err(|e| e.to_string())?;
    let places = ["/profile/Default/Cookies", "/profile/Default/Network/Cookies"];
    let file = places.iter().find_map(|place| disk.read(*place).ok()).ok_or("the disk has no cookies")?;
    let (cookies, version) = chromium_cookies(file).map_err(|e| e.to_string())?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let lines = cookies.iter().filter(|c| belongs(&c.host, host)).filter_map(|c| as_sent(c, version, now));
    Ok(lines.map(|(from, line)| asobi_engine::keep_cookie(&from, &line)).count())
}

/// Also what the site shares with its other addresses, such as "www." and "api.".
fn belongs(cookie: &str, host: &str) -> bool {
    let (cookie, host) = (cookie.trim_start_matches('.'), host.strip_prefix("www.").unwrap_or(host));
    let inside = |a: &str, b: &str| a.strip_suffix(b).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'));
    !cookie.is_empty() && (inside(cookie, host) || inside(host, cookie))
}

/// A cookie as its site sent it, and from where.
fn as_sent(c: &StoredCookie, version: i64, now: i64) -> Option<(String, String)> {
    let value = if c.secret.is_empty() { c.value.clone() } else { opened(&c.secret, &c.host, version)? };
    let host = c.host.trim_start_matches('.');
    let mut line = format!("{}={value}; Path={}", c.name, c.path);
    if host != c.host {
        line += &format!("; Domain={host}");
    }
    if let Some(until) = c.until {
        if until <= now {
            return None;
        }
        line += &format!("; Max-Age={}", until - now);
    }
    line += if c.secure { "; Secure" } else { "" };
    line += if c.http_only { "; HttpOnly" } else { "" };
    (!line.contains(char::is_control)).then(|| (format!("https://{host}{}", c.path), line))
}

/// Where a system has no safe place for a password, Chromium encrypts with the same one everywhere: "peanuts". This is the key it makes of that.
const KEY: [u8; 16] = [0xfd, 0x62, 0x1f, 0xe5, 0xa2, 0xb4, 0x02, 0x53, 0x9d, 0xfa, 0x14, 0x7c, 0xa9, 0x27, 0x27, 0x78];

fn opened(secret: &[u8], host: &str, version: i64) -> Option<String> {
    let secret = secret.strip_prefix(b"v10")?;
    let (blocks, rest) = secret.as_chunks::<16>();
    if !rest.is_empty() {
        return None;
    }
    let cipher = aes::Aes128::new(&KEY.into());
    let mut before = [b' '; 16];
    let mut plain = Vec::with_capacity(secret.len());
    for block in blocks {
        let mut out = (*block).into();
        cipher.decrypt_block(&mut out);
        plain.extend(out.iter().zip(before).map(|(a, b)| a ^ b));
        before = *block;
    }
    // The last byte says how many were added to fill the last block.
    let added = usize::from(*plain.last()?);
    plain.truncate(plain.len().checked_sub(added).filter(|_| (1..=16).contains(&added))?);
    // Since version 24 the value begins with its site, as a checksum.
    let value = if version >= 24 { plain.strip_prefix(Sha256::digest(host.as_bytes()).as_slice())? } else { &plain };
    String::from_utf8(value.to_vec()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = "-w -b @chromium-full.ext4 =profile.ext4 /usr/lib/chromium/chromium --no-sandbox https://www.start.example/";

    #[test]
    fn the_line_is_in_the_program() {
        // Also where a part ends in the middle of it.
        for before in [0, 10, (1 << 20) - 30, (1 << 20) - 5, 3 << 20] {
            let program = [vec![b'x'; before], b"\0chromium-full.ext4\0".to_vec(), LINE.into(), b"\0more\0".to_vec()].concat();
            assert_eq!(command(&program[..]).unwrap().as_deref(), Some(LINE), "{before}");
        }
        assert_eq!(command(&b"another program"[..]).unwrap(), None);
    }

    #[test]
    fn whose_cookies() {
        for (cookie, host, yes) in [
            ("site.example", "site.example", true), (".site.example", "www.site.example", true), ("www.site.example", "site.example", true),
            ("api.site.example", "www.site.example", true), (".site.example", "m.site.example", true),
            ("othersite.example", "site.example", false), ("site.example", "othersite.example", false), ("", "site.example", false),
        ] {
            assert_eq!(belongs(cookie, host), yes, "{cookie} {host}");
        }
    }

    /// The disk was made with mke2fs like that of Chromium NX, and its cookies by a real Chromium 159 with `--password-store=basic`. Only their
    /// end was moved to the year 2100.
    #[test]
    fn cookies_of_a_real_chromium() {
        let mut disk = Vec::new();
        flate2::read::GzDecoder::new(&include_bytes!("../tests/chromium/profile.ext4.gz")[..]).read_to_end(&mut disk).unwrap();
        let disk = Ext4::load(Box::new(disk)).unwrap();
        let (cookies, version) = chromium_cookies(disk.read("/profile/Default/Cookies").unwrap()).unwrap();
        let mut lines: Vec<_> = cookies.iter().filter(|c| belongs(&c.host, "site.example")).map(|c| as_sent(c, version, 4_102_444_700).unwrap()).collect();
        lines.sort();
        let long = format!("long={}; Path=/a; Max-Age=100", "x".repeat(40));
        assert_eq!(lines, [
            ("https://site.example/".into(), "wide=1; Path=/; Domain=site.example; Max-Age=100".into()),
            ("https://www.site.example/".into(), "session=secret; Path=/; Max-Age=100; HttpOnly".into()),
            ("https://www.site.example/a".to_string(), long),
        ]);
        assert!(as_sent(&cookies[0], version, 4_102_444_801).is_none());
    }
}
