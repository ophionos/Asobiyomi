//! Extension stores: reading the lists they publish (docs/specs/extension-stores.md). Everything here is from the internet, so
//! nothing is taken for granted.

use asobi_db::Store;
use serde_json::{json, Value};
use std::io::Read;

/// Fetches an address. Fails with a code for the interface.
pub type Fetch<'a> = &'a mut dyn FnMut(&str) -> Result<Vec<u8>, String>;

/// What we make of a list when it isn't one.
const NOT_A_STORE: &str = "not_a_store";
/// Far more than any list needs, and little enough to hold.
const UNPACKED: u64 = 32 << 20;

/// An extension that a store offers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub name: String,
    pub package: String,
    pub apk: String,
    pub icon: String,
    /// "1.6", also when the store wrote 1.60.
    pub lib_version: String,
    pub version_code: i64,
    pub version_name: String,
    pub language: String,
    pub adult: bool,
    /// (id, name, language)
    pub sources: Vec<(i64, String, String)>,
}

impl Offer {
    pub fn to_json(&self) -> Value {
        let sources: Vec<_> = self.sources.iter().map(|(id, name, lang)| json!([id, name, lang])).collect();
        json!({ "name": self.name, "package": self.package, "apk": self.apk, "icon": self.icon, "lib": self.lib_version,
            "code": self.version_code, "version": self.version_name, "language": self.language, "adult": self.adult,
            "sources": sources })
    }
    pub fn from_json(v: &Value) -> Offer {
        let sources = v["sources"].as_array().into_iter().flatten();
        Offer {
            name: text(&v["name"]),
            package: text(&v["package"]),
            apk: text(&v["apk"]),
            icon: text(&v["icon"]),
            lib_version: text(&v["lib"]),
            version_code: number(&v["code"]),
            version_name: text(&v["version"]),
            language: text(&v["language"]),
            adult: v["adult"] == true,
            sources: sources.map(|s| (number(&s[0]), text(&s[1]), text(&s[2]))).collect(),
        }
    }
}

/// Reads what is behind an address that the user typed.
pub fn find(address: &str, fetch: Fetch) -> Result<Store, String> {
    let mut address = address.trim().to_string();
    // An old store may name its successor, which may do so again.
    for _ in 0..3 {
        let bytes = unpack(fetch(&address)?)?;
        let v = match bytes.first() {
            Some(b'[') => {
                let base = address.strip_suffix("/index.min.json").ok_or(NOT_A_STORE)?;
                address = format!("{base}/repo.json");
                parse(&unpack(fetch(&address)?)?)?
            }
            Some(b'{') => parse(&bytes)?,
            _ => return check(new_store(&Message::read(&bytes).ok_or(NOT_A_STORE)?, &address).ok_or(NOT_A_STORE)?),
        };
        if let Some(meta) = v.get("meta").filter(|m| m.is_object()) {
            if let Some(next) = v["index_v2"].as_str().filter(|n| !n.is_empty()) {
                address = next.to_string();
                continue;
            }
            let name = text(&meta["name"]);
            return check(Store {
                index_url: address,
                badge_label: meta["shortName"].as_str().unwrap_or(&name).to_string(),
                name,
                signing_key: text(&meta["signingKeyFingerprint"]),
                contact_website: text(&meta["website"]),
                legacy: true,
                ..Store::default()
            });
        }
        return check(Store {
            index_url: address,
            name: text(&v["name"]),
            badge_label: text(&v["badgeLabel"]),
            signing_key: text(&v["signingKey"]),
            contact_website: text(&v["contact"]["website"]),
            contact_discord: text(&v["contact"]["discord"]),
            legacy: false,
            list_url: text(&v["extensionListUrl"]),
            icon_url: text(&v["iconUrl"]),
        });
    }
    Err(NOT_A_STORE.into())
}

fn check(mut store: Store) -> Result<Store, String> {
    store.signing_key = store.signing_key.trim().to_ascii_lowercase();
    // Without a key nothing from it could be installed.
    let key = store.signing_key.len() == 64 && store.signing_key.bytes().all(|b| b.is_ascii_hexdigit());
    if store.name.is_empty() || !key {
        return Err(NOT_A_STORE.into());
    }
    Ok(store)
}

/// What a store offers now.
pub fn offers(store: &Store, fetch: Fetch) -> Result<Vec<Offer>, String> {
    if store.legacy {
        let base = store.index_url.strip_suffix("/repo.json").ok_or(NOT_A_STORE)?;
        let list = parse(&unpack(fetch(&format!("{base}/index.min.json"))?)?)?;
        return Ok(list.as_array().ok_or(NOT_A_STORE)?.iter().map(|e| old_offer(e, base)).filter(usable).collect());
    }
    let separate = !store.list_url.is_empty();
    let bytes = unpack(fetch(if separate { &store.list_url } else { &store.index_url })?)?;
    let offers: Vec<Offer> = if bytes.first() == Some(&b'{') {
        let v = parse(&bytes)?;
        let list = if separate { &v } else { &v["extensionList"] };
        list["extensions"].as_array().ok_or(NOT_A_STORE)?.iter().map(new_offer_json).collect()
    } else {
        let message = Message::read(&bytes).ok_or(NOT_A_STORE)?;
        let list = if separate { message } else { message.message(101).ok_or(NOT_A_STORE)? };
        list.messages(1).iter().map(new_offer).collect()
    };
    Ok(offers.into_iter().filter(usable).collect())
}

/// The package becomes a file's name, so it may hold nothing else than a package's name does.
pub fn is_package(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 200
        && !name.starts_with('.')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
}

fn usable(offer: &Offer) -> bool {
    is_package(&offer.package) && !offer.apk.is_empty()
}

fn old_offer(e: &Value, base: &str) -> Offer {
    let (name, language, version) = (text(&e["name"]), text(&e["lang"]), text(&e["version"]));
    let name = name.split_once("Tachiyomi: ").map_or(name.as_str(), |n| n.1).to_string();
    let sources = e["sources"].as_array().into_iter().flatten();
    let package = text(&e["pkg"]);
    Offer {
        apk: format!("{base}/apk/{}", text(&e["apk"])),
        icon: format!("{base}/icon/{package}.png"),
        lib_version: lib_version(version.rsplit_once('.').map_or("", |v| v.0)),
        version_code: number(&e["code"]),
        adult: number(&e["nsfw"]) == 1,
        sources: sources.map(|s| (number(&s["id"]), text(&s["name"]), text(&s["lang"]))).collect(),
        version_name: version,
        name,
        package,
        language,
    }
}

fn new_offer_json(e: &Value) -> Offer {
    let warning = &e["contentWarning"];
    let sources = e["sources"].as_array().into_iter().flatten();
    with_language(Offer {
        name: text(&e["name"]),
        package: text(&e["packageName"]),
        apk: text(&e["resources"]["apkUrl"]),
        icon: text(&e["resources"]["iconUrl"]),
        lib_version: lib_version(&text(&e["extensionLib"])),
        version_code: number(&e["versionCode"]),
        version_name: text(&e["versionName"]),
        adult: warning == 3 || warning.as_str().is_some_and(|w| w.trim_start_matches("CONTENT_WARNING_") == "NSFW"),
        sources: sources.map(|s| (number(&s["id"]), text(&s["name"]), text(&s["language"]))).collect(),
        ..Offer::default()
    })
}

fn new_offer(e: &Message) -> Offer {
    let files = e.message(3).unwrap_or_default();
    with_language(Offer {
        name: e.text(1),
        package: e.text(2),
        apk: files.text(1),
        icon: files.text(2),
        lib_version: lib_version(&e.text(4)),
        version_code: e.number(5),
        version_name: e.text(6),
        adult: e.number(7) == 3,
        sources: e.messages(8).iter().map(|s| (s.number(1), s.text(2), s.text(3))).collect(),
        ..Offer::default()
    })
}

fn new_store(m: &Message, address: &str) -> Option<Store> {
    let contact = m.message(4)?;
    Some(Store {
        index_url: address.into(),
        name: m.text(1),
        badge_label: m.text(2),
        signing_key: m.text(3),
        contact_website: contact.text(1),
        contact_discord: contact.text(2),
        legacy: false,
        list_url: m.text(102),
        icon_url: m.text(5),
    })
}

/// An extension is in the language that all its sources share, or in "all".
fn with_language(mut offer: Offer) -> Offer {
    let first = offer.sources.first().map(|s| s.2.clone());
    offer.language = first.filter(|f| offer.sources.iter().all(|s| s.2 == *f)).unwrap_or_else(|| "all".into());
    offer
}

/// Stores write it as a number, so "1.6" and "1.60" are the same.
fn lib_version(text: &str) -> String {
    text.trim().parse::<f64>().map_or_else(|_| text.to_string(), |n| n.to_string())
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// Large numbers are sometimes written as text, because JavaScript rounds them.
fn number(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_str()?.parse().ok()).unwrap_or_default()
}

fn parse(bytes: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(bytes).map_err(|_| NOT_A_STORE.into())
}

fn unpack(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Ok(bytes);
    }
    let mut all = Vec::new();
    match flate2::read::GzDecoder::new(bytes.as_slice()).take(UNPACKED + 1).read_to_end(&mut all) {
        Ok(size) if size as u64 <= UNPACKED => Ok(all),
        _ => Err(NOT_A_STORE.into()),
    }
}

/// A protobuf message: its fields, each a number or bytes.
#[derive(Default)]
struct Message<'a>(Vec<(u64, Field<'a>)>);

enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

impl<'a> Message<'a> {
    fn read(mut from: &'a [u8]) -> Option<Message<'a>> {
        let mut fields = Vec::new();
        while !from.is_empty() {
            let tag = varint(&mut from)?;
            let field = match tag & 7 {
                0 => Field::Number(varint(&mut from)?),
                2 => {
                    let length = usize::try_from(varint(&mut from)?).ok()?;
                    let bytes = from.get(..length)?;
                    from = &from[length..];
                    Field::Bytes(bytes)
                }
                // Numbers of a fixed size. Our messages have none, but a newer store may.
                1 | 5 => {
                    from = from.get(if tag & 7 == 1 { 8 } else { 4 }..)?;
                    continue;
                }
                _ => return None,
            };
            fields.push((tag >> 3, field));
        }
        Some(Message(fields))
    }
    fn bytes(&self, number: u64) -> impl DoubleEndedIterator<Item = &'a [u8]> + '_ {
        self.0.iter().filter(move |f| f.0 == number).filter_map(|f| if let Field::Bytes(b) = f.1 { Some(b) } else { None })
    }
    fn text(&self, number: u64) -> String {
        self.bytes(number).next_back().map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default()
    }
    fn number(&self, number: u64) -> i64 {
        let last = self.0.iter().rev().filter(|f| f.0 == number);
        last.filter_map(|f| if let Field::Number(n) = f.1 { Some(n as i64) } else { None }).next().unwrap_or_default()
    }
    fn message(&self, number: u64) -> Option<Message<'a>> {
        Message::read(self.bytes(number).next_back()?)
    }
    fn messages(&self, number: u64) -> Vec<Message<'a>> {
        self.bytes(number).filter_map(Message::read).collect()
    }
}

fn varint(from: &mut &[u8]) -> Option<u64> {
    let mut value = 0u64;
    for i in 0..10 {
        let byte = *from.get(i)?;
        value |= u64::from(byte & 0x7f) << (7 * i);
        if byte & 0x80 == 0 {
            *from = &from[i + 1..];
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::Write;

    const KEY: &str = "00112233445566778899AABBCCDDEEFF00112233445566778899aabbccddeeff";

    struct Site(HashMap<String, Vec<u8>>);
    impl Site {
        fn new(files: &[(&str, &[u8])]) -> Site {
            Site(files.iter().map(|(n, b)| (format!("https://store.example/{n}"), b.to_vec())).collect())
        }
        fn find(&self, name: &str) -> Result<Store, String> {
            find(&format!(" https://store.example/{name} "), &mut |a| self.0.get(a).cloned().ok_or_else(|| "missing".into()))
        }
        fn offers(&self, store: &Store) -> Result<Vec<Offer>, String> {
            offers(store, &mut |a| self.0.get(a).cloned().ok_or_else(|| "missing".into()))
        }
    }

    fn gzip(bytes: &[u8]) -> Vec<u8> {
        let mut packer = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        packer.write_all(bytes).unwrap();
        packer.finish().unwrap()
    }

    fn put(to: &mut Vec<u8>, mut n: u64) {
        while n > 0x7f {
            to.push(n as u8 | 0x80);
            n >>= 7;
        }
        to.push(n as u8);
    }
    fn bytes(field: u64, content: &[u8]) -> Vec<u8> {
        let mut all = Vec::new();
        put(&mut all, field << 3 | 2);
        put(&mut all, content.len() as u64);
        all.extend(content);
        all
    }
    fn num(field: u64, n: i64) -> Vec<u8> {
        let mut all = Vec::new();
        put(&mut all, field << 3);
        put(&mut all, n as u64);
        all
    }

    fn expected() -> Offer {
        Offer {
            name: "Invented".into(),
            package: "org.example.invented".into(),
            apk: "https://store.example/apk/invented.apk".into(),
            icon: "https://store.example/icon/org.example.invented.png".into(),
            lib_version: "1.6".into(),
            version_code: 12,
            version_name: "1.6.12".into(),
            language: "en".into(),
            adult: true,
            sources: vec![(-6_000_000_000_000_000_001, "Invented".into(), "en".into())],
        }
    }

    fn old() -> (Vec<u8>, Vec<u8>) {
        let list = json!([{ "name": "Tachiyomi: Invented", "pkg": "org.example.invented", "apk": "invented.apk", "lang": "en",
            "code": 12, "version": "1.6.12", "nsfw": 1, "unknown": {},
            "sources": [{ "id": "-6000000000000000001", "lang": "en", "name": "Invented", "baseUrl": "" }] },
            { "name": "bad", "pkg": "../../evil", "apk": "x", "lang": "en", "code": 1, "version": "1.6.1", "nsfw": 0 }, 7]);
        let repo = json!({ "meta": { "name": "A store", "shortName": null, "website": "https://a.example",
            "signingKeyFingerprint": KEY } });
        (list.to_string().into(), repo.to_string().into())
    }

    fn new_list() -> Vec<u8> {
        let source = [num(1, -6_000_000_000_000_000_001), bytes(2, b"Invented"), bytes(3, b"en"), bytes(4, b"x")].concat();
        let files = [
            bytes(1, b"https://store.example/apk/invented.apk"),
            bytes(2, b"https://store.example/icon/org.example.invented.png"),
        ]
        .concat();
        let extension = [
            bytes(1, b"Invented"),
            bytes(2, b"org.example.invented"),
            bytes(3, &files),
            bytes(4, b"1.6"),
            num(5, 12),
            bytes(6, b"1.6.12"),
            num(7, 3),
            bytes(8, &source),
            num(99, 5),
        ]
        .concat();
        bytes(1, &extension)
    }

    fn new_head() -> Vec<u8> {
        [bytes(1, b"New store"), bytes(2, b"NEW"), bytes(3, KEY.as_bytes()), bytes(4, &bytes(1, b"https://a.example"))].concat()
    }

    #[test]
    fn the_old_format() {
        let (list, repo) = old();
        let site = Site::new(&[("index.min.json", &list), ("repo.json", &repo)]);
        for address in ["index.min.json", "repo.json"] {
            let store = site.find(address).unwrap();
            assert_eq!((store.name.as_str(), store.badge_label.as_str(), store.legacy), ("A store", "A store", true));
            assert_eq!(store.index_url, "https://store.example/repo.json");
            assert_eq!(store.signing_key, KEY.to_ascii_lowercase());
            assert_eq!(site.offers(&store).unwrap(), [expected()]);
        }
        let elsewhere = Site::new(&[("other.json", &list)]);
        assert_eq!(elsewhere.find("other.json").unwrap_err(), NOT_A_STORE);
        assert_eq!(elsewhere.find("nothing").unwrap_err(), "missing");
    }

    #[test]
    fn the_new_format_as_protobuf() {
        let whole = [new_head(), bytes(101, &new_list())].concat();
        let split = [new_head(), bytes(102, b"https://store.example/list.pb")].concat();
        let list = new_list();
        let (packed, packed_list) = (gzip(&whole), gzip(&list));
        for site in [
            Site::new(&[("s.pb", &whole)]),
            Site::new(&[("s.pb", &packed)]),
            Site::new(&[("s.pb", &split), ("list.pb", &list)]),
            Site::new(&[("s.pb", &split), ("list.pb", &packed_list)]),
        ] {
            let store = site.find("s.pb").unwrap();
            assert_eq!((store.name.as_str(), store.badge_label.as_str(), store.legacy), ("New store", "NEW", false));
            assert_eq!(site.offers(&store).unwrap(), [expected()]);
        }
    }

    #[test]
    fn the_new_format_as_json_and_an_old_store_that_leads_to_it() {
        let extension = |id: Value, warning: Value| {
            json!({ "name": "Invented", "packageName": "org.example.invented", "extensionLib": "1.60", "versionCode": 12,
                "versionName": "1.6.12", "contentWarning": warning, "sources": [{ "id": id, "name": "Invented", "language": "en" }],
                "resources": { "apkUrl": "https://store.example/apk/invented.apk",
                    "iconUrl": "https://store.example/icon/org.example.invented.png" } })
        };
        for (id, warning) in
            [(json!(-6_000_000_000_000_000_001i64), json!("NSFW")), (json!("-6000000000000000001"), json!("CONTENT_WARNING_NSFW"))]
        {
            let store = json!({ "name": "New store", "badgeLabel": "NEW", "signingKey": KEY, "contact": { "website": "w" },
                "extensionList": { "extensions": [extension(id, warning)] } })
            .to_string();
            let moved = json!({ "index_v2": "https://store.example/new.json", "meta": { "name": "old" } }).to_string();
            let site = Site::new(&[("new.json", store.as_bytes()), ("repo.json", moved.as_bytes())]);
            let store = site.find("repo.json").unwrap();
            assert_eq!((store.index_url.as_str(), store.legacy), ("https://store.example/new.json", false));
            assert_eq!(site.offers(&store).unwrap(), [expected()]);
        }
        let round = json!({ "index_v2": "https://store.example/repo.json", "meta": {} }).to_string();
        assert_eq!(Site::new(&[("repo.json", round.as_bytes())]).find("repo.json").unwrap_err(), NOT_A_STORE);
    }

    #[test]
    fn damaged_stores_are_an_error_and_never_a_crash() {
        let whole = [new_head(), bytes(101, &new_list())].concat();
        let packed = gzip(&whole);
        for file in [whole.as_slice(), &packed, &old().1] {
            for i in 0..file.len() {
                let _ = Site::new(&[("s", &file[..i])]).find("s");
                let mut changed = file.to_vec();
                changed[i] ^= 0x55;
                let site = Site::new(&[("s", &changed)]);
                if let Ok(store) = site.find("s") {
                    let _ = site.offers(&store);
                }
            }
        }
        for file in ["", "<html>", "{}", "[]", "{\"meta\":{\"name\":\"x\",\"signingKeyFingerprint\":\"short\"}}"] {
            assert_eq!(Site::new(&[("s", file.as_bytes())]).find("s").unwrap_err(), NOT_A_STORE, "{file}");
        }
        // 1 GB of zeros in 1 MB.
        let bomb = gzip(&vec![0; UNPACKED as usize + 1]);
        assert_eq!(Site::new(&[("s", &bomb)]).find("s").unwrap_err(), NOT_A_STORE);
    }

    #[test]
    fn an_offer_survives_storing() {
        assert_eq!(Offer::from_json(&expected().to_json()), expected());
    }
}
