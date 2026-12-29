// SPDX-License-Identifier: Apache-2.0
//! Cimawbas public watch IDs and explicitly linked season categories.
//! Never infer a show from a similar title, panel index or search result.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;

use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web, field},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
    templates::playback::Links,
};
use std::collections::{BTreeMap, BTreeSet};

struct Registration;

fn code(value: &str) -> Option<&str> {
    ((1..=64).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then_some(value)
}

fn vid(path: &str) -> Option<&str> {
    code(path.strip_prefix("watch.php?vid=")?)
}

fn category(path: &str) -> Option<String> {
    let raw = path.strip_prefix("category.php?cat=")?;
    if raw.len() > 384 || !raw.bytes().all(|c| c.is_ascii_alphanumeric() || b"%-_+".contains(&c)) {
        return None;
    }
    let name = web::form_value(raw)?;
    (!name.is_empty() && !arabic::blocked(&name)
        && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ')))
        .then_some(name)
}

fn series(title: &str) -> bool {
    ["مسلسل", "الموسم", "حلقة", "انمي", "أنمي"].iter().any(|s| title.contains(s))
        || coordinate(title).is_some()
}

fn coordinate(label: &str) -> Option<(u32, u32)> {
    label.to_ascii_lowercase().split(|c: char| !c.is_alphanumeric()).find_map(|word| {
        let (season, episode) = word.strip_prefix('s')?.split_once('e')?;
        Some((arabic::digits(season)?, arabic::digits(episode)?))
    })
}

fn season(label: &str) -> Option<u32> {
    if let Some(n) = coordinate(label).map(|p| p.0)
        .or_else(|| web::ordinal(label, &["الموسم", "موسم", "Season"]))
    {
        return Some(n);
    }
    if let Some((_, rest)) = label.split_once("الموسم") {
        let mut words = rest.split_whitespace();
        let base = match words.next()? {
            "الأول" | "الاول" | "الحادي" | "الواحد" => 1,
            "الثاني" | "الثانى" => 2,
            "الثالث" => 3,
            "الرابع" => 4,
            "الخامس" => 5,
            "السادس" => 6,
            "السابع" => 7,
            "الثامن" => 8,
            "التاسع" => 9,
            "العاشر" => 10,
            "العشرون" | "العشرين" => 20,
            _ => return None,
        };
        return Some(match words.next() {
            Some("عشر") if base < 10 => 10 + base,
            Some("والعشرين" | "والعشرون") if base < 10 => 20 + base,
            _ => base,
        });
    }
    label.to_ascii_lowercase().split(|c: char| !c.is_alphanumeric())
        .find_map(|word| word.strip_prefix('s').and_then(arabic::digits))
}

fn episode(label: &str) -> Option<u32> {
    coordinate(label).map(|v| v.1)
        .or_else(|| web::ordinal(label, &["الحلقة", "حلقة", "Episode", "Ep"]))
        .filter(|n| (1..=999_999).contains(n))
}

fn compatible(a: Option<u32>, b: Option<u32>) -> Result<Option<u32>> {
    if a.is_some() && b.is_some() && a != b {
        return Err(Failure::Stale);
    }
    Ok(a.or(b))
}

fn catalog(url: &str, page: Option<u32>) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let mut out = web::empty();
    let mut seen = BTreeSet::new();
    for row in web::rows(&body, "ul.pm-ul-browse-videos > li,ul#pm-grid > li", &[
        ("div.caption h3 a[href],a.postInner[href]", "href"),
        ("div.caption h3 a[href],a.postInner[href]", "title"),
        ("div.title,div.caption h3", ""), ("a[href*='watch.php']", "href"),
        ("a.postInner[href],a[href*='watch.php']", ""), ("img", "src"), ("img", "data-src"),
        ("div.ribon span.hot", ""),
    ], 256)? {
        let Some(url) = field(&row, 0).or_else(|| field(&row, 3)) else { continue };
        let Some(path) = web::path::<Registration>(url) else { continue };
        let Some(title) = field(&row, 1).or_else(|| field(&row, 2)).or_else(|| field(&row, 4))
            else { continue };
        if arabic::blocked(title) || vid(path).is_some() && (series(title)
            || field(&row, 7).is_some_and(|s| s.contains("مكتمل")))
        {
            continue;
        }
        if let Some(item) = web::item::<Registration>(
            path, title, field(&row, 5).or_else(|| field(&row, 6)),
        ) && seen.insert(item.key.clone()) {
            out.books.push(item);
        }
    }
    if let Some(n) = page {
        out.has_next_page = !out.books.is_empty()
            && web::rows(&body, "ul.pagination a[href]", &[("", "href")], 64)?
                .iter().filter_map(|r| field(r, 0)).any(|href| {
                    href.split(['?', '&']).filter_map(|v| v.strip_prefix("page="))
                        .filter_map(arabic::digits).any(|p| p > n)
                });
    }
    Ok(out)
}

fn episodes(path: &str, body: &str, title: &str) -> Result<Vec<Episode>> {
    let cat = category(path).ok_or(Failure::Permission)?;
    let group = compatible(season(&cat), season(title))?;
    let mut seen = BTreeSet::new();
    let mut episodes: BTreeMap<(Option<u32>, u32), Episode> = BTreeMap::new();
    let selector = concat!(
        "ul.pm-ul-browse-videos > li a[href*='watch.php'],ul#pm-grid > li a[href*='watch.php'],",
        ".AiredEPS a[href*='watch.php'],.SeasonsEpisodes a[href*='watch.php'],",
        ".SeasonsEpisodesMain .tabcontent a[href*='watch.php'],",
        ".SeasonsEpisodesMains .tabcontent a[href*='watch.php']"
    );
    for row in web::rows(body, selector, &[
        ("", "href"), ("", "title"), ("div.title", ""), ("", ""), ("div.topSpan2", ""),
    ], 512)? {
        let Some(id) = field(&row, 0).and_then(web::path::<Registration>).and_then(vid)
            else { continue };
        let Some(label) = field(&row, 1).or_else(|| field(&row, 2)).or_else(|| field(&row, 3))
            .filter(|s| !arabic::blocked(s) && s.len() <= 512) else { continue };
        let Some(n) = episode(label) else { continue };
        let season = compatible(group, compatible(season(label), field(&row, 4).and_then(season))?)?;
        let target = if let Some(s) = season {
            format!("s{s}e{n}/{id}")
        } else {
            format!("e{n}/{id}")
        };
        if let Some(prior) = episodes.get(&(season, n)) {
            if prior.target != target {
                return Err(Failure::Stale);
            }
            continue;
        }
        if !seen.insert(id.to_owned()) {
            return Err(Failure::Stale);
        }
        episodes.insert((season, n), Episode {
            target, title: label.to_owned(), number: Some(n),
            season: season.map(|s| (s, format!("الموسم {s}"))),
        });
    }
    Ok(episodes.into_values().collect())
}

fn selection(target: &str) -> Option<(&str, &str)> {
    let (tag, id) = target.split_once('/')?;
    if tag == "film" || coordinate(tag).is_some_and(|(s, e)| tag == format!("s{s}e{e}"))
        || tag.strip_prefix('e').and_then(arabic::digits).is_some_and(|e| tag == format!("e{e}"))
    {
        return Some((tag, code(id)?));
    }
    None
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.cimawbas";
    const KEY: &'static str = "cimawbas";
    const NAME: &'static str = "سيما وبس";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://vid.mycima.cc";
    const INFO: &'static str = "ابحث عن الأفلام وصفحات المواسم التي تتيح ملفات فيديو مباشرة.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "أحدث الأفلام"), ("series", "المسلسلات"),
        ("popular", "الأكثر مشاهدة"), ("new", "جديد الموقع"),
    ];

    fn catalog_path(raw: &str) -> Result<&str> {
        Self::kind(raw)?;
        Ok(raw)
    }

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let route = match section {
            "latest" => "movies",
            "series" => "all-series",
            "popular" => "topvideos",
            "new" => "newvideos",
            _ => return Err(Failure::Unsupported),
        };
        catalog(&format!("{}/{route}.php?&page={page}", Self::BASE), Some(page))
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 || arabic::blocked(query) {
            return Ok(web::empty());
        }
        let search = web::query(&format!("{}/search.php", Self::BASE), "keywords", query)?;
        catalog(&search.replace('+', "%20"), None)
    }

    fn kind(path: &str) -> Result<&'static str> {
        if vid(path).is_some() {
            return Ok("movie");
        }
        category(path).map(|_| "series").ok_or(Failure::Permission)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(path, body, &[
            ("h1[itemprop=name],h1", ""), ("[itemprop=description],div.pm-video-description", ""),
            ("meta[itemprop=thumbnailUrl]", "content"), ("title", ""),
            ("meta[property='og:image']", "content"),
        ], Some("a[href*='category.php'],a[href*='tag.php']"))?;
        if arabic::blocked(&info.title) || info.genres.iter().any(|s| arabic::blocked(s)) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, body)?;
        if let Some(id) = vid(path) {
            if series(&info.title)
                || !web::rows(body, ".SeasonsBox,.AiredEPS,.SeasonsEpisodes", &[("", "id")], 1)?
                    .is_empty()
            {
                return Err(Failure::Stale);
            }
            return Ok(vec![Episode {
                target: format!("film/{id}"), title: info.title, number: None, season: None,
            }]);
        }
        episodes(path, body, &info.title)
    }

    fn playable(target: &str) -> bool {
        selection(target).is_some()
    }

    fn load(target: &str, links: &mut Links) -> Result<()> {
        let (tag, id) = selection(target).ok_or(Failure::Permission)?;
        let path = format!("watch.php?vid={id}");
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        let info = Self::details(&path, &body)?;
        if tag == "film" {
            if series(&info.title) {
                return Err(Failure::Stale);
            }
        } else {
            let n = tag.rsplit_once('e').and_then(|(_, n)| arabic::digits(n));
            if episode(&info.title) != n {
                return Err(Failure::Stale);
            }
            compatible(season(tag), season(&info.title))?;
        }
        for row in web::rows(&body, "a.xtgo[href]", &[("", "href")], 4)? {
            let Some(next) = field(&row, 0) else { continue };
            let next = if let Some(absolute) = next.strip_prefix(Self::BASE) {
                absolute.strip_prefix('/').ok_or(Failure::Permission)?
            } else {
                next.strip_prefix('/').unwrap_or(next)
            };
            if next != format!("play.php?vid={id}") {
                return Err(Failure::Stale);
            }
        }
        let url = format!("{}/downloads.php?vid={id}", Self::BASE);
        let body = web::fetch::<Self>(&url)?;
        let selector = format!(
            "ul.downloadlist a[href]{0},div#pm-download a[href]{0},a.download-btn[href]{0}",
            arabic::PUBLIC,
        );
        let files = web::rows(&body, &selector, &[
            ("", "href"), ("strong", ""), ("", ""), ("", "type"), ("", "hreflang"),
        ], 64)?;
        if !arabic::collect(&url, &files, links)? {
            return Err(Failure::Unavailable);
        }
        Ok(())
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>>);
