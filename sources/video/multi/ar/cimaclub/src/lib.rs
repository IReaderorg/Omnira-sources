// SPDX-License-Identifier: Apache-2.0
//! re-3arabi/CimaClub/src/main/kotlin/com/cimaclub/CimaClubProvider.kt at a8fbff3a12d4.
//! Independently written for the site's public page controls only.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;

#[path = "../../egydead/src/sites.rs"]
pub mod sites;
use omnira_source_sdk::{content::{Page, Request}, templates::media::Edition};
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};

struct Registration;
impl Web for Registration {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.ar.cimaclub";
    const KEY: &'static str = "cimaclub";
    const NAME: &'static str = "CimaClub";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://cimacub.com";
    const INFO: &'static str = "اعثر على الأفلام والمسلسلات واختر الحلقة والمصدر المباشر من صفحة المشاهدة.";
    fn catalog_path(raw: &str) -> Result<&str> {
        arabic::route(raw)
    }
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("foreign", "أفلام أجنبي"), ("arab", "أفلام عربي"),
        ("india", "أفلام هندي"), ("asia", "أفلام آسيوية"), ("anime", "أفلام أنمي"),
        ("ramadan", "مسلسلات رمضان 2025"), ("foreign-tv", "مسلسلات أجنبي"),
        ("turkish", "مسلسلات تركية"), ("arab-tv", "مسلسلات عربي"),
        ("asia-tv", "مسلسلات آسيوية"), ("india-tv", "مسلسلات هندية"),
        ("anime-tv", "مسلسلات أنمي"), ("dubbed", "مسلسلات مدبلجة"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let category = match section {
            "foreign" => "افلام-اجنبي",
            "arab" => "افلام-عربي",
            "india" => "افلام-هندي",
            "asia" => "افلام-اسيوية",
            "anime" => "افلام-انمي",
            "ramadan" => "مسلسلات-رمضان-2025",
            "foreign-tv" => "مسلسلات-اجنبي",
            "turkish" => "مسلسلات-تركية",
            "arab-tv" => "مسلسلات-عربي",
            "asia-tv" => "مسلسلات-اسيوية",
            "india-tv" => "مسلسلات-هندية",
            "anime-tv" => "مسلسلات-انمي",
            "dubbed" => "مسلسلات-مدبلجة",
            _ => return Err(Failure::Unsupported),
        };
        let mut path = format!("/category/{category}/");
        if n > 1 {
            path.push_str(&format!("page/{n}/"));
        }
        let url = omnira_source_sdk::host::utilities::join(Self::BASE, &path)
            .map_err(|_| Failure::InvalidResponse)?;
        cards(&url, Some(n + 1))
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n != 1 || arabic::blocked(query) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/", Self::BASE), "s", query)?;
        cards(&url, None)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let name = web::form_value(path).ok_or(Failure::Permission)?;
        let slug = name.trim_end_matches('/');
        if slug.starts_with("series/") || slug.starts_with("مسلسل-") || slug.starts_with("season/") {
            return Ok("series");
        }
        if slug.starts_with("movie/") || slug.starts_with("فيلم-")
            || !slug.contains('/') && slug.contains('-') && !is_episode(slug)
        {
            return Ok("movie");
        }
        Err(Failure::InvalidResponse)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path, body, &[
                ("h1.PostTitle", ""), (".StoryArea p", ""), (".MainSingle .left .image img", "src"),
            ], Some(".TaxContent a[href*='/genre/']"),
        )?;
        if arabic::blocked(&info.title) || info.genres.iter().any(|g| arabic::blocked(g))
            || web::rows(body, ".half-tags li", &[("", "")], 64)?
                .iter().any(|row| web::field(row, 0).is_some_and(arabic::blocked))
        {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, html)?;
        if Self::kind(path)? == "movie" {
            if !web::rows(html, "section.allepcont .row a[href]", &[("", "href")], 2)?.is_empty() {
                return Err(Failure::Stale);
            }
            return arabic::film(path, &info.title);
        }
        let seasons = web::rows(
            html, "section.allseasonss .Small--Box a[href]", &[("", "href"), (".epnum", "")], 32,
        )?;
        let mut groups = arabic::Episodes::default();
        if seasons.is_empty() {
            let season = web::ordinal(&info.title, &["الموسم", "موسم", "Season"]);
            episodes(html, season, &mut groups)?;
        } else {
            let mut seen = std::collections::BTreeSet::new();
            let mut fetched = 0;
            for row in seasons {
                let Some(url) = web::field(&row, 0).and_then(arabic::url) else { continue };
                let Some(text) = web::field(&row, 1) else { continue };
                let Some(n) = arabic::digits(text)
                    .or_else(|| web::ordinal(text, &["الموسم", "موسم", "Season"])) else { continue };
                if !seen.insert(url.clone()) { continue }
                if url == format!("{}/{path}", Self::BASE) {
                    episodes(html, Some(n), &mut groups)?;
                } else {
                    let route = web::path::<Self>(&url).ok_or(Failure::Permission)?;
                    if Self::kind(route)? != "series" {
                        return Err(Failure::Stale);
                    }
                    if fetched >= 3 {
                        return Err(Failure::InvalidResponse);
                    }
                    let body = web::fetch::<Self>(&url)?;
                    let title = Self::details(route, &body)?.title;
                    if web::ordinal(&title, &["الموسم", "موسم", "Season"]).is_some_and(|m| m != n) {
                        return Err(Failure::Stale);
                    }
                    episodes(&body, Some(n), &mut groups)?;
                    fetched += 1;
                }
            }
        }
        Ok(groups.finish())
    }

    fn playable(target: &str) -> bool {
        let Ok(path) = arabic::expand(target) else { return false };
        if let Some(value) = web::form_value(&path)
            && is_episode(&value)
        {
            return true;
        }
        Self::kind(&path) == Ok("movie")
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        let mut path = arabic::expand(target)?;
        let slug = web::form_value(&path).ok_or(Failure::Permission)?;
        let series = is_episode(&slug);
        if req.extraction()?.1.is_some()
            || edition.work_kind != if series { "series" } else { "movie" }
        {
            return Err(Failure::Permission);
        }
        if !series {
            path = format!("{}/watch/", path.trim_end_matches('/'));
        }
        let url = format!("{}/{path}", Self::BASE);
        let body = web::fetch::<Self>(&url)?;
        let coordinate = slug.replace(['-', '_', '/'], " ");
        for row in web::rows(&body, ".half-tags li, h1.PostTitle", &[("", "")], 64)? {
            if let Some(text) = web::field(&row, 0) {
                if arabic::blocked(text) { return Err(Failure::Permission); }
                if series {
                    arabic::compatible(arabic::episode(&coordinate), arabic::episode(text))?;
                    arabic::compatible(arabic::season(&coordinate), arabic::season(text))?;
                } else if arabic::episode(text).is_some() {
                    return Err(Failure::Stale);
                }
            }
        }
        let mut files = sites::controls(&body, "ul#watch li[data-watch]", "data-watch")?;
        files.extend(sites::controls(&body, ".ServersList.Download a[href]", "href")?);
        sites::registered(req, edition, &url, files)
    }
}

fn is_episode(path: &str) -> bool {
    path.starts_with("episode/") || path.starts_with("episodes/") || path.contains("-الحلقة-")
        || path.contains("-حلقة-") || path.contains("-episode-")
}

fn cards(url: &str, next: Option<u32>) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let more = next.map(|n| arabic::more(&body, n)).transpose()?.unwrap_or(false);
    arabic::cards(&body, "div.BlocksHolder > div.Small--Box", &[
        ("a", "href"), ("inner--title > h2", ""), ("img", "data-src"), ("img", "src"), ("", ""),
    ], more)
}

fn episodes(body: &str, season: Option<u32>, groups: &mut arabic::Episodes) -> Result<()> {
    for row in web::rows(
        body, "section.allepcont .row a[href]",
        &[("", "href"), (".ep-info h2", ""), (".epnum", "")], 512,
    )? {
        let Some(href) = web::field(&row, 0) else { continue };
        let Some(path) = web::path::<Registration>(href).and_then(web::form_value) else { continue };
        if !is_episode(&path) { continue }
        let title = web::field(&row, 1).unwrap_or_default();
        let Some(n) = web::field(&row, 2).and_then(arabic::digits)
            .or_else(|| web::ordinal(title, &["الحلقة", "حلقة", "Episode"])) else { continue };
        groups.add(href, title, season, n)?;
    }
    Ok(())
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);
