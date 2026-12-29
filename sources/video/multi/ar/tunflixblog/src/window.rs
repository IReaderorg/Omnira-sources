// SPDX-License-Identifier: Apache-2.0
//! One series root and one selected season per index window. The guest
//! defines membership. Both posts must agree before any player request.
use crate::{Registration, seasons::listed};
use omnira_regional_video::{Site, web::{self, Hosted, Result, Web}};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
};
use std::hash::{DefaultHasher, Hash, Hasher};

pub type Group = Vec<(u32, String)>;

pub(super) fn fingerprint(path: &str, group: &[(u32, String)]) -> String {
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    group.hash(&mut h);
    format!("{:016x}", h.finish())
}

pub(super) fn position(raw: Option<&str>, mark: &str) -> Result<(usize, Option<String>)> {
    let Some(raw) = raw else { return Ok((0, None)) };
    let rest = raw.strip_prefix(mark).and_then(|s| s.strip_prefix(':')).ok_or(Failure::Stale)?;
    let (index, after) = rest.split_once(':').ok_or(Failure::Stale)?;
    let i = index.parse::<usize>().map_err(|_| Failure::Stale)?;
    if index != i.to_string() || after.contains(':') { return Err(Failure::Stale); }
    Ok((i, (!after.is_empty()).then(|| after.to_owned())))
}

fn page(req: &Request) -> Result<Page> {
    let path = &req.work_key;
    if Registration::kind(path)? != "series" {
        return Hosted::<Registration>::episodes(req);
    }
    let root = web::fetch::<Registration>(&format!("{}/{path}", Registration::BASE))?;
    let group = listed(path, &root)?;
    if group.is_empty() { return Registration::episode_page(req, &root); }
    Registration::details(path, &root)?;
    let mark = fingerprint(path, &group);
    let (index, after) = position(req.cursor.as_deref(), &mark)?;
    let (number, season) = group.get(index).ok_or(Failure::Stale)?;
    let html = if season == path {
        root
    } else {
        let other = web::fetch::<Registration>(&format!("{}/{season}", Registration::BASE))?;
        if listed(season, &other)? != group { return Err(Failure::Stale); }
        other
    };
    let selected = Request { work_key: season.clone(), cursor: after, ..req.clone() };
    let mut page = Registration::episode_page(&selected, &html)?;
    if page.work.collections.len() != 1 || page.work.collections[0].key != format!("s{number}") {
        return Err(Failure::Stale);
    }
    page.work.key.clone_from(path);
    page.next_cursor = match page.next_cursor {
        Some(key) => Some(format!("{mark}:{index}:{key}")),
        None if index + 1 < group.len() => Some(format!("{mark}:{}:", index + 1)),
        None => None,
    };
    Ok(page)
}

pub struct Catalogue;
impl Site for Catalogue {
    const ID: &'static str = Registration::ID;
    const NAME: &'static str = Registration::NAME;
    const LANG: &'static str = Registration::LANG;
    const BASE: &'static str = Registration::BASE;
    const INFO: &'static str = Registration::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Registration::LISTS;
    const HTML: bool = true;
    const NSFW: bool = Registration::NSFW;
    const EXTRACTOR_ROUTING: bool = Registration::EXTRACTOR_ROUTING;
    const EXTRACTOR_CHOICES: bool = Registration::EXTRACTOR_CHOICES;
    fn list(key: &str, n: u32) -> Result<BookPage> { Registration::list(key, n) }
    fn search(q: &str, n: u32) -> Result<BookPage> { Registration::search(q, n) }
    fn kind(path: &str) -> Result<&'static str> { Registration::kind(path) }
    fn details(path: &str) -> Result<BookDetails> { Hosted::<Registration>::details(path) }
    fn episodes(req: &Request) -> Result<Page> { page(req) }
    fn links(req: &Request, handle: &str, key: &str) -> Result<Page> {
        Hosted::<Registration>::links(req, handle, key)
    }
}
