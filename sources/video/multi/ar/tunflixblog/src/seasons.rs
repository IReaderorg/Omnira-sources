// SPDX-License-Identifier: Apache-2.0
//! Keep source-issued season paths and episode numbers. Never advance a
//! continuation onto a new season list after the original post changes.
use super::{Registration, arabic, literal::Literal, post, series};
use omnira_regional_video::{Site, web::{self, Hosted, Result, Web}};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    hash::{DefaultHasher, Hash, Hasher},
};

type Group = Vec<(u32, String)>;

fn listed(path: &str, body: &str) -> Result<Group> {
    if !body.contains("allSeriesData") { return Ok(Vec::new()); }
    let mut found = None;
    for section in body.split("<script").skip(1).take(64) {
        let Some((attrs, script)) = section.split_once('>') else { continue };
        let Some((script, _)) = script.split_once("</script>") else { continue };
        if attrs.contains("src=") { continue; }
        for statement in script.split(';') {
            let Some(line) = statement.trim_start().strip_prefix("const") else { continue };
            let Some(rest) = line.trim_start().strip_prefix("allSeriesData") else { continue };
            let mut data = Literal(rest);
            if !data.take("=") { continue; }
            if rest.len() > 128 * 1024 || !data.take("[") {
                return Err(Failure::InvalidResponse);
            }
            let mut count = 0;
            while !data.take("]") {
                count += 1;
                if count > 256 { return Err(Failure::InvalidResponse); }
                let fields = data.object(true).ok_or(Failure::InvalidResponse)?;
                let links = fields.get("links").and_then(Value::as_array)
                    .ok_or(Failure::InvalidResponse)?;
                if links.iter().any(|v| v.as_str().and_then(web::path::<Registration>) == Some(path)) {
                    if found.is_some() { return Err(Failure::Stale); }
                    let title = fields.get("title").and_then(Value::as_str).unwrap_or_default();
                    if arabic::blocked(title) { return Err(Failure::Permission); }
                    let names = fields.get("names").and_then(Value::as_array)
                        .filter(|names| !names.is_empty());
                    if names.is_some_and(|names| names.len() != links.len()) {
                        return Err(Failure::Stale);
                    }
                    let mut paths = BTreeSet::new();
                    let mut numbers = BTreeSet::new();
                    let mut seasons = Vec::new();
                    for (i, link) in links.iter().enumerate() {
                        let local = link.as_str().and_then(web::path::<Registration>)
                            .filter(|p| post(p) && series(p)).ok_or(Failure::Permission)?;
                        let name = names.and_then(|v| v[i].as_str()).unwrap_or_default();
                        if arabic::blocked(name) { return Err(Failure::Permission); }
                        let n = arabic::compatible(
                            arabic::season(local),
                            arabic::season(name).or_else(|| arabic::digits(name)),
                        )?.ok_or(Failure::Unavailable)?;
                        if !paths.insert(local) || !numbers.insert(n) { return Err(Failure::Stale); }
                        seasons.push((n, local.to_owned()));
                    }
                    seasons.sort_by_key(|(n, _)| *n);
                    found = Some(seasons);
                }
                if data.take("]") { break; }
                if !data.take(",") { return Err(Failure::InvalidResponse); }
            }
            if !data.0.trim().is_empty() { return Err(Failure::InvalidResponse); }
        }
    }
    Ok(found.unwrap_or_default())
}

fn fingerprint(path: &str, group: &[(u32, String)]) -> String {
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    group.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn position(raw: Option<&str>, mark: &str) -> Result<(usize, Option<String>)> {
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

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: &str = "2026/12/river-s1.html";
    const SECOND: &str = "2026/12/river-s2.html";

    #[test]
    fn exact_membership_and_cursor_bind_every_season() {
        let body = format!(
            "<script>const allSeriesData = [{{ title:'River', links:['/{SECOND}','/{FIRST}'], names:['2','1'] }}];</script>"
        );
        let group = listed(FIRST, &body).unwrap();
        assert_eq!(group, vec![(1, FIRST.into()), (2, SECOND.into())]);
        let mark = fingerprint(FIRST, &group);
        assert_eq!(position(Some(&format!("{mark}:1:")), &mark), Ok((1, None)));
        let changed = fingerprint(FIRST, &group[..1]);
        assert!(position(Some(&format!("{mark}:1:")), &changed).is_err());
        assert!(listed(FIRST, &body.replace(SECOND, FIRST)).is_err());
        assert!(listed(FIRST, &body.replace("'/2026/12/river-s2.html'", "'https://elsewhere.example.org/river-s2.html'")).is_err());
        assert!(listed(FIRST, &body.replace("'2','1'", "'1','2'")).is_err());
    }
}
