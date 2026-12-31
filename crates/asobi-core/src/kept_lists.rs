//! What a source's lists held, on the card. Making a long list out of a site's answer takes an extension far longer than the
//! download, so the finished list is kept: only which manga, because the library has the rest.

use crate::app::App;
use crate::cache::key;
use crate::limits::{LATEST_OLD, LISTS_IN_MEMORY, LIST_OLD, LIST_PART};
use crate::network::Stop;
use crate::{log, Reply};
use asobi_db::{now_ms, Listed};
use serde_json::{json, Value};
use std::time::Duration;

/// A list as far as someone went through it.
pub(crate) struct KeptList {
    key: String,
    /// When its first page came.
    at: i64,
    pages: Vec<ListPage>,
}

#[derive(Clone)]
struct ListPage {
    ids: Vec<i64>,
    more: bool,
}

/// Which list, and which page of it.
#[derive(Clone)]
pub(crate) struct Which {
    pub key: String,
    /// From 1.
    pub page: usize,
    old: Duration,
}

impl Which {
    /// `about`: everything that another list would differ in.
    pub fn new(about: &[&str], latest: bool, page: usize) -> Which {
        Which { key: key(about), page, old: if latest { LATEST_OLD } else { LIST_OLD } }
    }
}

impl KeptList {
    fn read(key: &str, text: &[u8]) -> Option<KeptList> {
        let all: Value = serde_json::from_slice(text).ok()?;
        let page = |p: &Value| {
            let ids = p["ids"].as_array()?.iter().map(Value::as_i64).collect::<Option<_>>()?;
            Some(ListPage { ids, more: p["more"].as_bool()? })
        };
        let pages = all["pages"].as_array()?.iter().map(page).collect::<Option<_>>()?;
        Some(KeptList { key: key.into(), at: all["at"].as_i64()?, pages })
    }

    fn write(&self) -> String {
        let pages: Value = self.pages.iter().map(|p| json!({ "ids": p.ids, "more": p.more })).collect();
        json!({ "at": self.at, "pages": pages }).to_string()
    }

    /// A console's clock may be wrong, or be set back.
    fn page(&self, which: &Which) -> Option<ListPage> {
        let age = now_ms() - self.at;
        (0..which.old.as_millis() as i64).contains(&age).then(|| self.pages.get(which.page.checked_sub(1)?).cloned())?
    }
}

impl App {
    /// Answers from what is kept, or gives the request to `ask`.
    pub(crate) fn kept_list(&mut self, reply: Reply, which: Which, parts: bool, ask: impl FnOnce(&mut App, Reply) + Send + 'static) {
        if self.kept_lists.iter().any(|l| l.key == which.key) {
            return self.answer_kept(reply, which, parts, ask);
        }
        let (cache, back) = (self.pages_on_card.clone(), self.back.clone());
        self.pool.run(reply.stop.clone(), move |_| {
            let found = cache.get(&which.key).and_then(|text| KeptList::read(&which.key, &text));
            back.run(move |app| {
                if let Some(list) = found.filter(|l| app.kept_lists.iter().all(|k| k.key != l.key)) {
                    app.remember_list(list);
                }
                app.answer_kept(reply, which, parts, ask);
            });
        });
    }

    fn answer_kept(&mut self, reply: Reply, which: Which, parts: bool, ask: impl FnOnce(&mut App, Reply)) {
        let page = self.kept_lists.iter().find(|l| l.key == which.key).and_then(|l| l.page(&which));
        // The library may have been put aside since, or cleared.
        let found = page.and_then(|p| Some((self.library(|l| l.listed(&p.ids)).ok()??, p.more)));
        match found {
            Some((list, more)) => {
                log::line(&format!("page {} of a list, {} manga: kept", which.page, list.len()));
                send_list(&reply, &list, more, parts);
            }
            None => ask(self, reply),
        }
    }

    fn remember_list(&mut self, list: KeptList) {
        self.kept_lists.retain(|l| l.key != list.key);
        if self.kept_lists.len() >= LISTS_IN_MEMORY {
            self.kept_lists.remove(0);
        }
        self.kept_lists.push(list);
    }

    /// Keeps a page that the source gave. A new first page ends what was known about the others: they moved.
    pub(crate) fn keep_list_page(&mut self, which: &Which, list: &[Listed], more: bool) {
        let page = ListPage { ids: list.iter().map(|m| m.id).collect(), more };
        if which.page == 1 {
            // Nothing found may be a site in trouble. The old one doesn't count any more either.
            let pages = if list.is_empty() { Vec::new() } else { vec![page] };
            self.remember_list(KeptList { key: which.key.clone(), at: now_ms(), pages });
        } else if let Some(known) = self.kept_lists.iter_mut().find(|l| l.key == which.key && l.pages.len() + 1 == which.page) {
            known.pages.push(page);
        } else {
            return;
        }
        let Some(known) = self.kept_lists.iter().find(|l| l.key == which.key) else { return };
        let (cache, key, text) = (self.pages_on_card.clone(), which.key.clone(), known.write());
        self.pool.run(Stop::default(), move |_| {
            if let Err(e) = cache.put(&key, text.as_bytes()) {
                log::line(&format!("a list was not kept: {e}"));
            }
        });
    }
}

/// In parts if the interface can take them: it draws between two of them.
pub(crate) fn send_list(reply: &Reply, list: &[Listed], more: bool, parts: bool) {
    let some = |list: &[Listed]| -> Value {
        list.iter().map(|m| json!({ "id": m.id, "title": m.title, "favorite": m.favorite })).collect()
    };
    let first = if parts { list.len().saturating_sub(1) / LIST_PART * LIST_PART } else { 0 };
    for part in list[..first].chunks(LIST_PART) {
        reply.send("part", json!({ "manga": some(part) }));
    }
    reply.send("manga", json!({ "manga": some(&list[first..]), "more": more }));
}
