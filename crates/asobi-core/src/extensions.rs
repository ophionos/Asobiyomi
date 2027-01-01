//! Stores, extensions, and the sources and settings that come with them (docs/specs/extension-stores.md).
//!
//! | Request | Events |
//! |---|---|
//! | `stores` | `stores`: a list of `url`, `name`, `website` |
//! | `add_store` with `url`; `remove_store` with `url` | `store` with `name`; `done` |
//! | `extensions`, `refresh`: ask the stores again | `extensions`: a list (below), and `failed`: a list of `name`, `error`, `detail` |
//! | `install` with `package` and `store` | `done` |
//! | `trust` with `file`: use a file that the user put on the card | `done` |
//! | `remove_extension` with `package` | `done` |
//! | `delete_cookies` with `package`: those of its sources' addresses; without: all | `done` with `count` |
//! | `counts`, for the tabs | `counts`: how many `new` chapters since `new_seen` (updates.rs), and how many `extensions` have an update |
//! | `sources` | `sources`: a list of `id`, `name`, `language`, `latest`, `configurable`, `adult`, `package`. The last one is the reader's own files: `local`, without a name, and `empty` if there are none |
//! | `languages` | `languages`: of all installed sources and all offers |
//! | `preferences` with `source`; `set_preference` with `source`, `key`, `value` | `preferences`: a list; the same |
//!
//! An extension in that list has `package`, `name`, `language`, `adult`, `version`, `sources` (how many), and a `state`:
//! `installed`, `update` (with `new_version`), `available`, `too_old` (made for another version of Mihon), or `untrusted` (only
//! `file`). `store` is where it can be installed from.
//!
//! Their own error codes: `not_a_store`, `known_store`, `lib_version`, `damaged`, `unsigned`, `wrong_signature`,
//! `other_signer` (signed by someone else than the store says, or than the installed version), `not_as_listed`.

use crate::app::{replace_file, App};
use crate::limits::{EXTENSION_FILE, EXTENSION_STACK};
use crate::network::{get, user_agent, MakeHost};
use crate::signature::{signer, Refused};
use crate::stores::{self, is_package, Offer};
use crate::{lock, log, Fail, Reply};
use asobi_engine::{give_back, set_host, Extension, Manifest};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The version of the interface between Mihon and its extensions that we support.
const LIB_VERSION: &str = "1.6";

pub(crate) struct Source {
    pub package: String,
    pub name: String,
    pub language: String,
    /// Of its extension.
    pub version: i64,
    latest: bool,
    configurable: bool,
    adult: bool,
}

/// An extension's file after all checks.
struct Checked {
    manifest: Manifest,
    key: String,
    sources: Value,
}

impl From<Refused> for Fail {
    fn from(r: Refused) -> Fail {
        Fail::new(match r {
            Refused::Damaged => "damaged",
            Refused::Unsigned => "unsigned",
            Refused::Wrong | Refused::Unknown => "wrong_signature",
        })
    }
}

fn lib_version(version_name: &str) -> &str {
    version_name.rsplit_once('.').map_or("", |v| v.0)
}

/// Checks who signed the file, and only then opens it. Blocks for a second or two.
fn check(apk: Vec<u8>, expected_key: Option<&str>, host: MakeHost) -> Result<Checked, Fail> {
    if apk.len() > EXTENSION_FILE {
        return Err(Fail::new("too_large"));
    }
    let key = signer(&apk)?;
    if expected_key.is_some_and(|k| k != key) {
        return Err(Fail::new("other_signer"));
    }
    let open = move || -> Result<(Manifest, Value), Fail> {
        set_host(host());
        let extension = Extension::open(&apk, &user_agent())?;
        let adult = extension.manifest.adult;
        let sources = extension.sources()?;
        let sources = sources.iter().map(|s| {
            json!({ "id": s.id, "name": s.name, "lang": s.lang, "latest": s.latest, "configurable": s.configurable, "adult": adult })
        });
        Ok((extension.manifest.clone(), sources.collect()))
    };
    // dexvm needs a large stack, and leaves nothing behind when its thread ends.
    let thread = std::thread::Builder::new().name("check".into()).stack_size(EXTENSION_STACK).spawn(move || {
        let opened = open();
        give_back();
        opened
    });
    let opened = thread.map_err(|_| Fail::new("no_thread"))?.join().map_err(|_| Fail::new("extension_broken"))?;
    let (manifest, sources) = opened.map_err(|f| Fail { code: "extension_broken".into(), detail: f.detail })?;
    if !is_package(&manifest.package) {
        return Err(Fail::new("not_as_listed"));
    }
    if lib_version(&manifest.version_name) != LIB_VERSION {
        return Err(Fail::new("lib_version"));
    }
    Ok(Checked { manifest, key, sources })
}

impl App {
    fn extension_file(&self, package: &str) -> PathBuf {
        self.dir.join("extensions").join(format!("{package}.apk"))
    }

    pub(crate) fn load_extensions(&mut self) {
        let _ = std::fs::create_dir_all(self.dir.join("extensions"));
        for e in self.library(|l| l.extensions()).unwrap_or_default() {
            crate::app::finish_replacing(&self.extension_file(&e.package));
            self.know(&e);
        }
        let file = crate::app::read_json(&self.dir.join("stores.json"));
        for (store, offers) in file.as_object().into_iter().flatten() {
            let offers = offers.as_array().into_iter().flatten().map(Offer::from_json).collect();
            self.offers.push((store.clone(), offers));
        }
    }

    /// Makes an extension's sources usable.
    pub(crate) fn know(&mut self, e: &asobi_db::Extension) {
        self.sources.retain(|_, s| s.package != e.package);
        self.forget_answers();
        let list: Value = serde_json::from_str(&e.sources).unwrap_or_default();
        for s in list.as_array().into_iter().flatten() {
            let text = |key: &str| s[key].as_str().unwrap_or_default().to_string();
            let source = Source {
                package: e.package.clone(),
                name: text("name"),
                language: text("lang"),
                version: e.version_code,
                latest: s["latest"] == true,
                configurable: s["configurable"] == true,
                adult: s["adult"] == true,
            };
            self.sources.insert(s["id"].as_i64().unwrap_or_default(), source);
        }
        self.workers.install(&e.package, self.extension_file(&e.package), e.signing_key.clone(), e.preferences.clone());
    }

    /// What extensions said about pages and covers, which other settings or another version may change.
    fn forget_answers(&mut self) {
        self.lists.clear();
        lock(&self.headers).clear();
    }

    /// Gives the request back when it isn't one of these.
    pub(crate) fn extension_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        let text = |key: &str| r[key].as_str().unwrap_or_default().to_string();
        match name {
            "stores" => {
                let list = self.library(|l| l.stores());
                let list = list.map(|l| l.iter().map(|s| json!({ "url": s.index_url, "name": s.name, "website": s.contact_website })).collect());
                reply.end("stores", list.map(|l: Value| json!({ "stores": l })));
            }
            "add_store" => self.add_store(reply, text("url")),
            "remove_store" => {
                let url = text("url");
                let result = self.library(|l| l.remove_store(&url));
                self.offers.retain(|(store, _)| *store != url);
                self.save_offers();
                reply.end("done", result.map(|()| json!({})));
            }
            "extensions" if r["refresh"] == true => self.refresh_stores(reply),
            "extensions" => {
                let list = self.extension_list();
                reply.end("extensions", list.map(|l| json!({ "extensions": l, "failed": [] })));
            }
            "counts" => {
                let counts = self.counts();
                reply.end("counts", counts);
            }
            "install" => self.install(reply, &text("package"), &text("store")),
            "trust" => self.trust(reply, &text("file")),
            "remove_extension" => {
                let package = text("package");
                let result = self.library(|l| l.remove_extension(&package));
                if result.is_ok() {
                    if self.keep_incognito_sources(&package) {
                        let _ = self.save_settings();
                    }
                    self.workers.remove(&package);
                    self.sources.retain(|_, s| s.package != package);
                    self.forget_answers();
                    if is_package(&package) {
                        let _ = std::fs::remove_file(self.extension_file(&package));
                    }
                    log::line(&format!("removed {package}"));
                }
                reply.end("done", result.map(|()| json!({})));
            }
            "delete_cookies" => match r["package"].as_str() {
                None => {
                    let count = asobi_engine::delete_cookies(None);
                    self.save_cookies();
                    reply.send("done", json!({ "count": count }));
                }
                Some(package) => {
                    let back = self.back.clone();
                    // The extension knows its addresses. Some let the user change them.
                    self.workers.run(package, reply.stop.clone(), move |e| {
                        let homes = e.map_err(Fail::from).and_then(|e| Ok(e.sources()?.into_iter().map(|s| s.home).collect::<Vec<_>>()));
                        back.run(move |app| {
                            let result = homes.map(|homes| json!({ "count": asobi_engine::delete_cookies(Some(&homes)) }));
                            app.save_cookies();
                            reply.end("done", result);
                        });
                    });
                }
            },
            "sources" => {
                let mut list: Vec<_> = self.sources.iter().collect();
                list.sort_by_key(|(id, s)| (s.language.clone(), s.name.to_lowercase(), **id));
                let list: Value = (list.iter())
                    .map(|(id, s)| {
                        json!({ "id": id, "name": s.name, "language": s.language, "latest": s.latest,
                            "configurable": s.configurable, "adult": s.adult, "package": s.package })
                    })
                    .chain([self.local.as_source()])
                    .collect();
                reply.send("sources", json!({ "sources": list }));
            }
            "languages" => {
                let offered = self.offers.iter().flat_map(|(_, offers)| offers).map(|o| &o.language);
                let all: BTreeSet<&String> = self.sources.values().map(|s| &s.language).chain(offered).filter(|l| !l.is_empty()).collect();
                reply.send("languages", json!({ "languages": all }));
            }
            "preferences" => self.preferences(reply, r["source"].as_i64().unwrap_or_default(), None),
            "set_preference" => {
                self.preferences(reply, r["source"].as_i64().unwrap_or_default(), Some((text("key"), r["value"].clone())));
            }
            _ => return Some(reply),
        }
        None
    }

    fn add_store(&mut self, reply: Reply, url: String) {
        let back = self.back.clone();
        self.fetch_with(reply.stop.clone(), move |fetch| match stores::find(&url, fetch) {
            Err(fail) => reply.fail(&fail),
            Ok(store) => {
                let offers = stores::offers(&store, fetch);
                back.run(move |app| {
                    let offers = match offers {
                        Ok(offers) => offers,
                        Err(fail) => return reply.fail(&fail),
                    };
                    let known = app.library(|l| l.stores()).unwrap_or_default();
                    // The same key under another address would be the same store twice.
                    if known.iter().any(|s| s.index_url == store.index_url || s.signing_key == store.signing_key) {
                        return reply.error("known_store");
                    }
                    let result = app.library(|l| l.save_store(&store));
                    if result.is_ok() {
                        log::line(&format!("a store was added, with {} extensions", offers.len()));
                        app.offers.push((store.index_url.clone(), offers));
                        app.save_offers();
                    }
                    reply.end("store", result.map(|()| json!({ "name": store.name })));
                });
            }
        });
    }

    fn refresh_stores(&mut self, reply: Reply) {
        let known = match self.library(|l| l.stores()) {
            Ok(known) => known,
            Err(fail) => return reply.fail(&fail),
        };
        let back = self.back.clone();
        self.fetch_with(reply.stop.clone(), move |fetch| {
            let mut new = Vec::new();
            let mut failed = Vec::new();
            for store in known {
                match stores::offers(&store, fetch) {
                    Ok(offers) => new.push((store.index_url, offers)),
                    Err(fail) => failed.push(json!({ "name": store.name, "error": fail.code, "detail": fail.detail })),
                }
            }
            back.run(move |app| {
                // The user may have removed one in the meantime.
                let known = app.library(|l| l.stores()).unwrap_or_default();
                for (url, offers) in new.into_iter().filter(|(url, _)| known.iter().any(|s| s.index_url == *url)) {
                    app.offers.retain(|(store, _)| *store != url);
                    app.offers.push((url, offers));
                }
                app.save_offers();
                reply.end("extensions", app.extension_list().map(|l| json!({ "extensions": l, "failed": failed })));
            });
        });
    }

    fn save_offers(&self) {
        let mut all = json!({});
        for (store, offers) in &self.offers {
            all[store] = offers.iter().map(Offer::to_json).collect();
        }
        if let Err(e) = replace_file(&self.dir.join("stores.json"), all.to_string().as_bytes()) {
            log::line(&format!("the stores' lists were not saved: {e}"));
        }
    }

    /// Installed first, then what is offered, each by name.
    fn extension_list(&mut self) -> Result<Value, Fail> {
        let installed = self.library(|l| l.extensions())?;
        let known = self.library(|l| l.stores())?;
        let mut list = Vec::new();
        let mut files: Vec<String> = std::fs::read_dir(self.dir.join("extensions"))
            .into_iter()
            .flatten()
            .filter_map(|f| f.ok()?.file_name().into_string().ok())
            .filter(|f| f.ends_with(".apk") && !f.starts_with('.'))
            .collect();
        files.sort();
        for e in &installed {
            files.retain(|f| *f != e.file);
            let source = self.sources.values().find(|s| s.package == e.package);
            let mine = self.sources.values().filter(|s| s.package == e.package);
            let language = source.map(|s| s.language.clone()).filter(|l| mine.clone().all(|s| s.language == *l));
            let mut entry = json!({ "package": e.package, "name": e.name, "language": language.as_deref().unwrap_or("all"),
                "adult": source.is_some_and(|s| s.adult), "version": e.version_name, "sources": mine.count(), "state": "installed",
                "store": e.store_url });
            if let Some((store, offer)) = self.newer(&known, e) {
                entry["state"] = "update".into();
                entry["new_version"] = offer.version_name.clone().into();
                entry["store"] = store.index_url.clone().into();
            }
            list.push(entry);
        }
        list.sort_by_key(|e| e["state"] != "update");
        list.extend(files.iter().map(|file| json!({ "file": file, "name": file, "state": "untrusted", "language": "all" })));
        let mut offered: Vec<Value> = Vec::new();
        for (store, offers) in &self.offers {
            for o in offers.iter().filter(|o| !installed.iter().any(|e| e.package == o.package)) {
                offered.push(json!({ "package": o.package, "name": o.name, "language": o.language, "adult": o.adult,
                    "version": o.version_name, "sources": o.sources.len(), "store": store,
                    "state": if o.lib_version == LIB_VERSION { "available" } else { "too_old" } }));
            }
        }
        offered.sort_by_key(|e| e["name"].as_str().unwrap_or_default().to_lowercase());
        list.extend(offered);
        Ok(list.into())
    }

    /// A newer version of an extension, as far as the stores said when they were asked last. Only from someone with the same key:
    /// anything else couldn't be installed over it.
    fn newer<'a>(&'a self, known: &'a [asobi_db::Store], e: &asobi_db::Extension) -> Option<(&'a asobi_db::Store, &'a Offer)> {
        known.iter().filter(|s| s.signing_key == e.signing_key).find_map(|s| {
            let offers = &self.offers.iter().find(|(url, _)| *url == s.index_url)?.1;
            let offer = offers.iter().find(|o| o.package == e.package)?;
            (offer.version_code > e.version_code && offer.lib_version == LIB_VERSION).then_some((s, offer))
        })
    }

    /// The numbers on the tabs. Nobody is asked over the network for them.
    fn counts(&mut self) -> Result<Value, Fail> {
        let seen = self.setting("new_seen", 0);
        let new = self.library(|l| l.count_new(seen))?;
        let (installed, known) = self.library(|l| Ok((l.extensions()?, l.stores()?)))?;
        let updates = installed.iter().filter(|e| self.newer(&known, e).is_some()).count();
        Ok(json!({ "new": new, "extensions": updates }))
    }

    fn install(&mut self, reply: Reply, package: &str, store: &str) {
        let known = self.library(|l| Ok((l.stores()?, l.extensions()?)));
        let (known, installed) = match known {
            Ok(known) => known,
            Err(fail) => return reply.fail(&fail),
        };
        let offer = self.offers.iter().find(|(url, _)| url == store).and_then(|(_, o)| o.iter().find(|o| o.package == package));
        let (Some(store), Some(offer)) = (known.into_iter().find(|s| s.index_url == store), offer.cloned()) else {
            return reply.error("not_found");
        };
        if offer.lib_version != LIB_VERSION {
            return reply.error("lib_version");
        }
        if installed.iter().any(|e| e.package == package && e.signing_key != store.signing_key) {
            return reply.error("other_signer");
        }
        let (back, new_host) = (self.back.clone(), self.host.clone());
        self.pool.run(reply.stop.clone(), move |host| {
            let result = get(host, &offer.apk, Vec::new()).and_then(|apk| {
                let checked = check(apk.clone(), Some(&store.signing_key), new_host)?;
                if checked.manifest.package != offer.package || checked.manifest.version_code != offer.version_code {
                    return Err(Fail::new("not_as_listed"));
                }
                Ok((apk, checked))
            });
            back.run(move |app| {
                let result = result.and_then(|(apk, checked)| {
                    // Asked to stop in the last moment.
                    if reply.cancelled() {
                        return Err(Fail::new("cancelled"));
                    }
                    app.keep(&apk, checked, &offer.name, &store.index_url)
                });
                if let Err(fail) = &result {
                    log::line(&format!("not installed: {} {} {}", offer.package, fail.code, fail.detail));
                }
                reply.end("done", result.map(|()| json!({})));
            });
        });
    }

    fn trust(&mut self, reply: Reply, file: &str) {
        if file.contains(['/', '\\', ':']) || !file.ends_with(".apk") {
            return reply.error("bad_request");
        }
        let path = self.dir.join("extensions").join(file);
        let (back, host) = (self.back.clone(), self.host.clone());
        self.pool.run(reply.stop.clone(), move |_| {
            let result = std::fs::read(&path)
                .map_err(|_| Fail::new("not_found"))
                .and_then(|apk| Ok((check(apk.clone(), None, host)?, apk)));
            back.run(move |app| {
                let result = result.and_then(|(checked, apk)| {
                    let package = checked.manifest.package.clone();
                    let known = app.library(|l| l.extensions())?;
                    if known.iter().any(|e| e.package == package && e.signing_key != checked.key) {
                        return Err(Fail::new("other_signer"));
                    }
                    let stores = app.library(|l| l.stores())?;
                    let store = stores.iter().find(|s| s.signing_key == checked.key).map_or("", |s| s.index_url.as_str());
                    let name = package.rsplit('.').next().unwrap_or(&package).to_string();
                    app.keep(&apk, checked, &name, store)?;
                    if path != app.extension_file(&package) {
                        let _ = std::fs::remove_file(&path);
                    }
                    Ok(())
                });
                reply.end("done", result.map(|()| json!({})));
            });
        });
    }

    /// Puts a checked file in its place, then writes it down. A crash in between leaves a file that isn't trusted yet, or an
    /// update that no longer fits what was written down: the user sees that and installs it again.
    fn keep(&mut self, apk: &[u8], c: Checked, name: &str, store: &str) -> Result<(), Fail> {
        let package = &c.manifest.package;
        let path = self.extension_file(package);
        // The version before stays in use until this one is written down (`know`), also when that fails.
        replace_file(&path, apk).map_err(|e| {
            log::line(&format!("FAILED to write an extension: {e}"));
            Fail::new("storage")
        })?;
        let file = Path::new(&path).file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut row = asobi_db::Extension {
            package: package.clone(),
            name: name.into(),
            version_code: c.manifest.version_code,
            version_name: c.manifest.version_name.clone(),
            lib_version: lib_version(&c.manifest.version_name).into(),
            store_url: store.into(),
            signing_key: c.key,
            file,
            sources: c.sources.to_string(),
            preferences: "{}".into(),
        };
        self.library(|l| {
            for s in c.sources.as_array().into_iter().flatten() {
                l.remember_source(
                    s["id"].as_i64().unwrap_or_default(),
                    s["name"].as_str().unwrap_or_default(),
                    s["lang"].as_str().unwrap_or_default(),
                )?;
            }
            // An update keeps the user's settings.
            if let Some(old) = l.extensions()?.into_iter().find(|e| e.package == row.package) {
                row.preferences = old.preferences;
            }
            l.save_extension(&row)
        })?;
        self.know(&row);
        // It works without them too.
        let _ = self.use_kept_settings();
        // A source from Mihon's backup had no language until now.
        self.link_all_downloads();
        log::line(&format!("installed {} {}", row.package, row.version_name));
        Ok(())
    }

    /// A source's settings, after changing one if asked to.
    fn preferences(&mut self, reply: Reply, source: i64, change: Option<(String, Value)>) {
        let Some(package) = self.sources.get(&source).map(|s| s.package.clone()) else {
            return reply.error("not_installed");
        };
        let (back, name) = (self.back.clone(), package.clone());
        self.workers.run(&name, reply.stop.clone(), move |extension| {
            let result = extension.map_err(Fail::from).and_then(|e| {
                let mut kept = None;
                if let Some((key, value)) = change {
                    e.set_preference(source, &key, &value)?;
                    kept = Some(e.preferences_to_keep()?);
                }
                Ok((e.preferences(source)?, kept))
            });
            back.run(move |app| {
                let result = result.and_then(|(list, kept)| {
                    if let Some(kept) = kept {
                        app.library(|l| l.save_preferences(&package, &kept))?;
                        app.workers.keep_preferences(&package, kept);
                        log::line(&format!("settings kept: {}", log::named(&package)));
                        app.forget_answers();
                    }
                    let list: Value = (list.iter())
                        .map(|p| {
                            json!({ "kind": p.kind.name(), "key": p.key, "title": p.title, "summary": p.summary,
                                "enabled": p.enabled, "value": p.value, "entries": p.entries, "values": p.values })
                        })
                        .collect();
                    Ok(json!({ "preferences": list }))
                });
                reply.end("preferences", result);
            });
        });
    }
}
