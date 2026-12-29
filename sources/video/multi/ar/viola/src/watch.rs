// SPDX-License-Identifier: Apache-2.0
//! Fixed PHP watch/play pages. The two registrations use independent
//! origins. Only a provider-issued video ID enters the work or player key.
use crate::{LAYOUT, Registration, arabic, players};
use omnira_regional_video::{
    Site,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Layout {
    Viola,
    Shahid,
}

pub(super) struct Catalog;

fn valid(id: &str) -> bool {
    (1..=48).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn read_id<'a>(raw: &'a str, page: &str) -> Option<&'a str> {
    let path = if raw.starts_with("https://") {
        raw.strip_prefix(Registration::BASE)?.strip_prefix('/')?
    } else if raw.starts_with("//") {
        raw.strip_prefix(Registration::BASE.strip_prefix("https:")?)?
            .strip_prefix('/')?
    } else {
        raw.strip_prefix('/')
            .or_else(|| raw.strip_prefix("./"))
            .unwrap_or(raw)
    };
    let id = path.strip_prefix(page)?.strip_prefix(".php?vid=")?;
    valid(id).then_some(id)
}

pub(super) fn work(key: &str) -> Result<(&'static str, &str)> {
    let (kind, id) = key.split_once('/').ok_or(Failure::Permission)?;
    if !valid(id) {
        return Err(Failure::Permission);
    }
    match kind {
        "movie" => Ok(("movie", id)),
        "series" => Ok(("series", id)),
        _ => Err(Failure::Permission),
    }
}

fn document(key: &str) -> Result<String> {
    let (_, id) = work(key)?;
    web::fetch::<Registration>(&format!("{}/watch.php?vid={id}", Registration::BASE))
}

fn title_is_series(title: &str) -> bool {
    title.contains("الموسم")
        || title.contains("حلقة")
        || title.contains("مسلسل")
        || arabic::episode(title).is_some()
}

pub(super) fn cards(
    body: &str,
    selector: &str,
    more: bool,
    filter: Option<&str>,
) -> Result<BookPage> {
    let fields: &[web::Field] = match LAYOUT {
        Layout::Viola => &[
            ("", "href"),
            ("", "title"),
            ("", ""),
            ("img", "data-echo"),
            ("img", "data-src"),
            ("img", "src"),
        ],
        Layout::Shahid => &[
            ("a[href*='watch.php?vid=']", "href"),
            ("a[href*='watch.php?vid=']", "title"),
            (".caption h3 a", ""),
            ("img", "src"),
            ("a[href*='watch.php?vid=']", ""),
            (".ep", "class"),
        ],
    };
    let mut books = web::empty();
    let mut seen = BTreeMap::new();
    let filter = filter.map(str::to_lowercase);
    for row in web::rows(body, selector, fields, 256)? {
        let Some(id) = web::field(&row, 0).and_then(|v| read_id(v, "watch")) else {
            continue;
        };
        let Some(title) = web::field(&row, 1)
            .or_else(|| web::field(&row, 2))
            .or_else(|| {
                (LAYOUT == Layout::Shahid)
                    .then(|| web::field(&row, 4))
                    .flatten()
            })
        else {
            continue;
        };
        if arabic::blocked(title)
            || filter
                .as_ref()
                .is_some_and(|s| !title.to_lowercase().contains(s))
        {
            continue;
        }
        let kind = if title_is_series(title)
            || (LAYOUT == Layout::Shahid && web::field(&row, 5).is_some())
        {
            "series"
        } else {
            "movie"
        };
        if let Some(old) = seen.insert(id.to_owned(), kind) {
            if old != kind {
                return Err(Failure::Stale);
            }
            continue;
        }
        let image = match LAYOUT {
            Layout::Viola => (3..=5)
                .filter_map(|i| web::field(&row, i))
                .find(|s| !s.contains("templates") && !s.starts_with("data:")),
            Layout::Shahid => web::field(&row, 3),
        };
        if let Some(book) = web::item::<Registration>(&format!("{kind}/{id}"), title, image) {
            books.books.push(book);
        }
    }
    books.has_next_page = more && !books.books.is_empty();
    Ok(books)
}

pub(super) fn info(path: &str, body: &str) -> Result<BookDetails> {
    let fields: &[web::Field] = match LAYOUT {
        Layout::Viola => &[
            ("meta[property='og:title']", "content"),
            ("meta[property='og:description']", "content"),
            ("meta[property='og:image']", "content"),
        ],
        Layout::Shahid => &[
            ("h1", ""),
            ("div[itemprop=description]", ""),
            ("meta[property='og:image']", "content"),
        ],
    };
    let info = web::info::<Registration>(path, body, fields, None)?;
    if arabic::blocked(&info.title) {
        return Err(Failure::Permission);
    }
    Ok(info)
}

fn identifiers(html: &str) -> Result<BTreeSet<String>> {
    let mut ids = BTreeSet::new();
    for row in web::rows(
        html,
        "a[href*='play.php?vid=']:not([onclick]):not([hidden])",
        &[("", "href")],
        16,
    )? {
        if let Some(id) = web::field(&row, 0).and_then(|s| read_id(s, "play")) {
            ids.insert(id.to_owned());
        }
    }
    Ok(ids)
}

pub(super) fn entries(path: &str, body: &str) -> Result<Vec<Episode>> {
    let (kind, show) = work(path)?;
    let details = info(path, body)?;
    let mut season_labels = vec![];
    if LAYOUT == Layout::Shahid {
        for row in web::rows(body, "div.SeasonsBoxUL button.tablinks", &[("", "")], 64)? {
            let label = web::field(&row, 0).ok_or(Failure::InvalidResponse)?;
            let season = arabic::season(label)
                .or_else(|| arabic::digits(label))
                .ok_or(Failure::InvalidResponse)?;
            season_labels.push(season);
        }
    }
    let rows = web::rows(
        body,
        "div[id^=Season],div[id^=Season] a[href*='watch.php?vid=']",
        &[("", "id"), ("", "href"), ("", "title"), ("", "")],
        512,
    )?;
    if rows.len() >= 512 {
        return Err(Failure::InvalidResponse);
    }
    let mut season = None;
    let mut order = BTreeMap::<(u32, u32), Episode>::new();
    let mut listed = false;
    let mut seen = BTreeSet::new();
    let mut selected = BTreeSet::new();
    for row in rows {
        let Some(link) = web::field(&row, 1) else {
            let tab = web::field(&row, 0)
                .and_then(|s| s.strip_prefix("Season"))
                .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
            season = match (LAYOUT, tab) {
                (Layout::Viola, Some(n)) => {
                    if !seen.insert(n.to_owned()) {
                        return Err(Failure::Stale);
                    }
                    Some(seen.len() as u32)
                }
                (Layout::Shahid, Some(n)) => n
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| season_labels.get(n))
                    .copied(),
                _ => None,
            };
            continue;
        };
        listed = true;
        let id = read_id(link, "watch").ok_or(Failure::Permission)?;
        let label = web::field(&row, 2)
            .or_else(|| web::field(&row, 3))
            .ok_or(Failure::InvalidResponse)?;
        if arabic::blocked(label) {
            continue;
        }
        let season_hint = arabic::compatible(
            arabic::season(label),
            web::field(&row, 3).and_then(arabic::season),
        )?;
        let s = arabic::compatible(season, season_hint)?.ok_or(Failure::InvalidResponse)?;
        let visible =
            web::field(&row, 3).and_then(|v| arabic::episode(v).or_else(|| arabic::digits(v)));
        let n = arabic::compatible(arabic::episode(label), visible)?
            .or_else(|| arabic::digits(label))
            .ok_or(Failure::InvalidResponse)?;
        let target = format!("{path}/{s}/{n}/{id}");
        if let Some(old) = order.get(&(s, n)) {
            if old.target != target {
                return Err(Failure::Stale);
            }
            continue;
        }
        if !selected.insert(id.to_owned()) {
            return Err(Failure::Stale);
        }
        order.insert(
            (s, n),
            Episode {
                target,
                title: label.to_owned(),
                season: Some((s, format!("الموسم {s}"))),
                number: Some(n),
            },
        );
    }
    if !order.is_empty() {
        if kind != "series" {
            return Err(Failure::Stale);
        }
        return Ok(order.into_values().collect());
    }
    if !season_labels.is_empty() || listed {
        return Err(Failure::Unavailable);
    }
    let play = match LAYOUT {
        Layout::Shahid => show.to_owned(),
        Layout::Viola => {
            let mut list = identifiers(body)?;
            if list.len() > 1 {
                return Err(Failure::Stale);
            }
            list.pop_first().ok_or(Failure::Unavailable)?
        }
    };
    let mut single = web::film::<Registration>(&format!("movie/{show}/{play}"), &details.title)?;
    if kind == "series" {
        let ep = arabic::episode(&details.title).ok_or(Failure::Unavailable)?;
        let s = arabic::season(&details.title).unwrap_or(1);
        for row in &mut single {
            row.target = format!("{path}/{s}/{ep}/{play}");
            row.number = Some(ep);
            row.season = Some((s, format!("الموسم {s}")));
        }
    } else if title_is_series(&details.title) {
        return Err(Failure::Stale);
    }
    Ok(single)
}

fn target(raw: &str) -> Option<(&str, &str)> {
    let mut fields = raw.split('/');
    let kind = fields.next()?;
    let show = fields.next().filter(|v| valid(v))?;
    match kind {
        "series" => {
            for _ in 0..2 {
                let n = fields.next()?;
                if n != arabic::digits(n)?.to_string() {
                    return None;
                }
            }
        }
        "movie" => {}
        _ => return None,
    }
    let id = fields.next().filter(|v| valid(v))?;
    fields
        .next()
        .is_none()
        .then_some((&raw[..kind.len() + 1 + show.len()], id))
}

pub(super) fn playable(handle: &str) -> bool {
    target(handle).is_some()
}

pub(super) fn open(req: &Request, edition: Edition<'_>, handle: &str) -> Result<Page> {
    let (key, vid) = target(handle).ok_or(Failure::Permission)?;
    if req.extraction()?.1.is_some() || work(key)?.0 != edition.work_kind {
        return Err(Failure::Permission);
    }
    let list = entries(key, &document(key)?)?;
    if !list.iter().any(|row| row.target == handle) {
        return Err(Failure::Stale);
    }
    players::load(req, edition, vid)
}

impl Site for Catalog {
    const ID: &'static str = Registration::ID;
    const NAME: &'static str = Registration::NAME;
    const LANG: &'static str = Registration::LANG;
    const BASE: &'static str = Registration::BASE;
    const INFO: &'static str = Registration::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Registration::LISTS;
    const HTML: bool = true;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    fn kind(path: &str) -> Result<&'static str> {
        Ok(work(path)?.0)
    }
    fn list(id: &str, page: u32) -> Result<BookPage> {
        Registration::list(id, page)
    }
    fn search(q: &str, page: u32) -> Result<BookPage> {
        Registration::search(q, page)
    }
    fn details(path: &str) -> Result<BookDetails> {
        info(path, &document(path)?)
    }
    fn episodes(req: &Request) -> Result<Page> {
        Registration::episode_page(req, &document(&req.work_key)?)
    }
    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page> {
        Hosted::<Registration>::links(req, handle, provider)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_ids_only() {
        assert_eq!(read_id("/watch.php?vid=r07", "watch"), Some("r07"));
        for href in [
            "https://outside.example.org/watch.php?vid=r07",
            "/watch.php?vid=r07&other=2",
            "play.php?vid=r07",
            "/watch.php?vid=../r",
        ] {
            assert_eq!(read_id(href, "watch"), None);
        }
        assert!(target("series/show/01/7/e7").is_none());
        assert!(target("movie/show/wrong/extra").is_none());
    }
}
