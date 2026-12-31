//! Updates of the app itself: looks for a newer release on GitHub, and fetches and checks it. tools/release.sh makes the files.
//!
//! The checksum shows that the file arrived as it was published. It doesn't show who published it: that rests on HTTPS and on
//! the project's account.

use crate::limits::APP_FILE;
use crate::stores::Fetch;
use crate::Fail;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};

const LATEST: &str = "https://api.github.com/repos/ophionos/Asobiyomi/releases/latest";
/// Files from elsewhere aren't taken, whatever the answer says.
const FILES: &str = "https://github.com/ophionos/Asobiyomi/releases/download/";
/// Where the app is in the zip.
const APP: &str = "switch/asobiyomi.nro";

const UNUSABLE: &str = "unusable_release";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// "0.2.0"
    pub version: String,
    /// What the release says about itself, in Markdown.
    pub notes: String,
    pub size: u64,
    zip: String,
    checksums: String,
}

/// The newest release, if it is newer than `current`. Drafts and test releases don't count.
pub fn find(current: &str, fetch: Fetch) -> Result<Option<Release>, Fail> {
    let answer = match fetch(LATEST) {
        // There is no release yet.
        Err(e) if e.code == "http" && e.detail == "404" => return Ok(None),
        other => other?,
    };
    let v: Value = serde_json::from_slice(&answer).map_err(|_| UNUSABLE)?;
    let tag = v["tag_name"].as_str().ok_or(UNUSABLE)?;
    let version = tag.strip_prefix('v').unwrap_or(tag);
    if numbers(version).ok_or(UNUSABLE)? <= numbers(current).ok_or(UNUSABLE)? {
        return Ok(None);
    }
    let file = |name: &str| {
        let file = v["assets"].as_array()?.iter().find(|a| a["name"] == name)?;
        let address = file["browser_download_url"].as_str().filter(|a| a.starts_with(FILES))?;
        Some((address.to_string(), file["size"].as_u64()?))
    };
    let (zip, size) = file(&format!("asobiyomi-{version}.zip")).ok_or(UNUSABLE)?;
    let (checksums, _) = file("checksums.txt").ok_or(UNUSABLE)?;
    Ok(Some(Release { version: version.into(), notes: v["body"].as_str().unwrap_or_default().into(), size, zip, checksums }))
}

/// "0.10.1" is newer than "0.9". Only numbers: a test version is not offered to anyone.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut found = [0; 3];
    let mut parts = version.split('.');
    for (to, part) in found.iter_mut().zip(parts.by_ref()) {
        *to = Some(part).filter(|p| p.bytes().all(|b| b.is_ascii_digit()))?.parse().ok()?;
    }
    parts.next().is_none().then_some(found)
}

/// The app's new file, whole and checked.
pub fn fetch(release: &Release, fetch: Fetch) -> Result<Vec<u8>, Fail> {
    let list = String::from_utf8(fetch(&release.checksums)?).map_err(|_| UNUSABLE)?;
    let name = format!("asobiyomi-{}.zip", release.version);
    // As sha256sum writes it. A star before the name means the same.
    let expected = list.lines().filter_map(|l| l.split_once(' ')).find(|l| l.1.trim_start_matches([' ', '*']) == name).ok_or(UNUSABLE)?.0;
    let zip = fetch(&release.zip)?;
    let found: String = Sha256::digest(&zip).iter().map(|b| format!("{b:02x}")).collect();
    if !found.eq_ignore_ascii_case(expected) {
        return Err("damaged_download".into());
    }
    let mut app = Vec::new();
    let mut zip = zip::ZipArchive::new(Cursor::new(zip)).map_err(|_| UNUSABLE)?;
    zip.by_name(APP).map_err(|_| UNUSABLE)?.take(APP_FILE).read_to_end(&mut app).map_err(|_| UNUSABLE)?;
    if !is_app(&app) {
        return Err(UNUSABLE.into());
    }
    Ok(app)
}

/// A program for the Switch that isn't cut off: its header says how long the program is. Icon and pictures come after it.
fn is_app(file: &[u8]) -> bool {
    let size = file.get(0x18..0x1c).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    file.get(0x10..0x14) == Some(b"NRO0") && size.is_some_and(|s| s > 0x80 && s <= file.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;
    use std::io::Write;

    fn app(length: usize) -> Vec<u8> {
        let mut file = vec![7; length];
        file[0x10..0x14].copy_from_slice(b"NRO0");
        file[0x18..0x1c].copy_from_slice(&1000u32.to_le_bytes());
        file
    }

    /// GitHub's answers for one release: address and content.
    fn site(tag: &str, inside: &str, app: &[u8]) -> HashMap<String, Vec<u8>> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(inside, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(app).unwrap();
        let zip = zip.finish().unwrap().into_inner();
        let sum: String = Sha256::digest(&zip).iter().map(|b| format!("{b:02x}")).collect();
        let name = format!("asobiyomi-{}.zip", tag.trim_start_matches('v'));
        let asset = |name: &str, size: usize| json!({ "name": name, "size": size, "browser_download_url": format!("{FILES}{tag}/{name}") });
        let latest = json!({ "tag_name": tag, "body": "New: things", "assets": [asset("checksums.txt", 200), asset(&name, zip.len())] });
        let sums = format!("{sum}  {name}\n{}  asobiyomi.elf\n", "0".repeat(64));
        HashMap::from([
            (LATEST.to_string(), latest.to_string().into_bytes()),
            (format!("{FILES}{tag}/checksums.txt"), sums.into_bytes()),
            (format!("{FILES}{tag}/{name}"), zip),
        ])
    }

    fn update(current: &str, site: &HashMap<String, Vec<u8>>) -> Result<Option<Vec<u8>>, String> {
        let mut get = |a: &str| site.get(a).cloned().ok_or(Fail { code: "http".into(), detail: "404".into() });
        let found = find(current, &mut get).map_err(|e| e.code)?;
        found.map(|r| super::fetch(&r, &mut get)).transpose().map_err(|e| e.code)
    }

    #[test]
    fn which_is_newer() {
        for (tag, current, newer) in [
            ("v0.2.0", "0.1.9", true), ("v0.10.0", "0.9.9", true), ("1.0", "0.99.99", true), ("v0.2.0", "0.2.0", false),
            ("v0.2", "0.2.0", false), ("v0.1.9", "0.2.0", false),
        ] {
            assert_eq!(update(current, &site(tag, APP, &app(2000))).unwrap().is_some(), newer, "{tag} after {current}");
        }
        assert_eq!(update("0.1.0", &HashMap::new()), Ok(None), "no release yet");
        for tag in ["v0.3.0-beta", "nightly", "v1.2.3.4", "v1..2", "v+1.0.0", "v99999999999.0.0"] {
            assert_eq!(update("0.1.0", &site(tag, APP, &app(2000))), Err(UNUSABLE.into()), "{tag}");
        }
    }

    #[test]
    fn only_a_whole_app_from_the_right_place() {
        let good = site("v0.2.0", APP, &app(2000));
        assert_eq!(update("0.1.0", &good), Ok(Some(app(2000))));

        let zip = format!("{FILES}v0.2.0/asobiyomi-0.2.0.zip");
        let mut damaged = good.clone();
        *damaged.get_mut(&zip).unwrap().last_mut().unwrap() ^= 1;
        assert_eq!(update("0.1.0", &damaged), Err("damaged_download".into()));
        damaged.get_mut(&zip).unwrap().truncate(100);
        assert_eq!(update("0.1.0", &damaged), Err("damaged_download".into()));

        let mut unlisted = good.clone();
        unlisted.insert(format!("{FILES}v0.2.0/checksums.txt"), format!("{}  other.zip\n", "0".repeat(64)).into_bytes());
        assert_eq!(update("0.1.0", &unlisted), Err(UNUSABLE.into()));

        let mut elsewhere = good.clone();
        let answer = String::from_utf8(good[LATEST].clone()).unwrap().replace("github.com/ophionos", "github.com/someone");
        elsewhere.insert(LATEST.into(), answer.into_bytes());
        assert_eq!(update("0.1.0", &elsewhere), Err(UNUSABLE.into()));

        // Another file in the zip, one that is no program, and one that is cut off.
        assert_eq!(update("0.1.0", &site("v0.2.0", "asobiyomi.nro", &app(2000))), Err(UNUSABLE.into()));
        assert_eq!(update("0.1.0", &site("v0.2.0", APP, b"<html>")), Err(UNUSABLE.into()));
        assert_eq!(update("0.1.0", &site("v0.2.0", APP, &app(999))), Err(UNUSABLE.into()));
        assert_eq!(update("0.1.0", &HashMap::from([(LATEST.into(), b"<html>".to_vec())])), Err(UNUSABLE.into()));
    }
}
