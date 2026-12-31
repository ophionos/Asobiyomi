//! The stage 1 check, shared by the PC tests and the diagnostics screen: from opening an extension to one page image.

use crate::{Error, Extension, Image, Result};
use std::time::Instant;

/// One finished step, reported as soon as it ends.
#[derive(Clone, Debug)]
pub struct Step {
    pub name: &'static str,
    /// Wall-clock time, waiting for the network included.
    pub ms: u128,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct Flow {
    pub titles: usize,
    pub chapters: usize,
    pub pages: usize,
    pub image: Image,
}

/// Runs open -> sources -> popular -> search -> update -> pages -> image. `lang` picks the source ("en"); without a
/// match the first source is used. Stops at the first failure, whose message starts with the step's name.
pub fn run_flow(apk: &[u8], lang: &str, user_agent: &str, mut report: impl FnMut(&Step)) -> Result<Flow> {
    fn step<T>(
        name: &'static str,
        report: &mut impl FnMut(&Step),
        work: impl FnOnce() -> Result<(T, String)>,
    ) -> Result<T> {
        let started = Instant::now();
        let (value, detail) = work().map_err(|e| Error { message: format!("{name}: {}", e.message), ..e })?;
        report(&Step { name, ms: started.elapsed().as_millis(), detail });
        Ok(value)
    }
    let none = |what: &str| Error::new("empty", format!("no {what}"));

    let ext = step("open", &mut report, || Ok((Extension::open(apk, user_agent)?, format!("{} KB", apk.len() / 1024))))?;
    let source = step("sources", &mut report, || {
        let all = ext.sources()?;
        let pick = all.iter().find(|s| s.lang == lang).or(all.first()).cloned().ok_or_else(|| none("sources"))?;
        let detail = format!("{} ({}), {} in all", pick.name, pick.lang, all.len());
        Ok((pick, detail))
    })?;
    let popular = step("popular", &mut report, || {
        let list = ext.popular(source.id, 1)?;
        let detail = format!("{} titles", list.manga.len());
        Ok((list, detail))
    })?;
    let manga = popular.manga.first().cloned().ok_or_else(|| none("manga"))?;
    step("search", &mut report, || {
        let list = ext.search(source.id, &manga.title, &serde_json::json!([]), 1)?;
        Ok(((), format!("{} titles", list.manga.len())))
    })?;
    let (_, chapters) = step("update", &mut report, || {
        let r = ext.update(source.id, &manga)?;
        let detail = format!("{} chapters", r.1.len());
        Ok((r, detail))
    })?;
    let chapter = chapters.first().cloned().ok_or_else(|| none("chapters"))?;
    let pages = step("pages", &mut report, || {
        let p = ext.pages(source.id, &chapter)?;
        let detail = format!("{} pages", p.len());
        Ok((p, detail))
    })?;
    let page = pages.first().cloned().ok_or_else(|| none("pages"))?;
    let image = step("image", &mut report, || {
        let i = ext.image(source.id, &page)?;
        let detail = format!("{} KB", i.bytes.len() / 1024);
        Ok((i, detail))
    })?;
    Ok(Flow { titles: popular.manga.len(), chapters: chapters.len(), pages: pages.len(), image })
}
