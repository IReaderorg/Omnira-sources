// SPDX-License-Identifier: Apache-2.0
//! re-3arabi/eseek/src/main/kotlin/com/eseek/eseek.kt at a8fbff3a12d4.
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
    const ID: &'static str = "org.omnira.ar.qeseh";
    const KEY: &'static str = "qeseh";
    const NAME: &'static str = "عشق 2";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://qeseh.net";
    const INFO: &'static str = "تصفّح الأفلام التركية والمسلسلات واختر الفيديو المباشر من صفحة العرض.";
    fn catalog_path(raw: &str) -> Result<&str> {
        arabic::route(raw)
    }
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("shows", "جميع المسلسلات"),
        ("films", "أفلام تركية"),
        ("latest", "آخر الحلقات"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let prefix = match section {
            "shows" => "all-series/page",
            "films" => "category/الأفلام-التركية/page",
            "latest" => "page",
            _ => return Err(Failure::Unsupported),
        };
        let url = omnira_source_sdk::host::utilities::join(Self::BASE, &format!("/{prefix}/{n}"))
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
        let path = web::form_value(path).ok_or(Failure::Permission)?;
        match path.trim_end_matches('/').split_once('/') {
            Some(("movies", name)) if !name.is_empty() => Ok("movie"),
            Some(("series" | "serial" | "episode" | "episodes", name)) if !name.is_empty() => Ok("series"),
            None if path.contains('-') => Ok("series"),
            _ => Err(Failure::InvalidResponse),
        }
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path, html, &[
                ("div.info h1", ""), ("div.story", ""), ("div.cover img", "data-src"),
                ("div.info h1 a", ""), ("div.cover img", "src"),
            ], None,
        )?;
        if arabic::blocked(&info.title) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let details = Self::details(path, html)?;
        if Self::kind(path)? == "movie" {
            player(html)?;
            return arabic::film(path, &details.title);
        }
        // Recent-episode cards can point at an episode. Follow only the
        // explicit, same-origin parent once and read its published numbers.
        let parent = web::rows(html, "div.singleSeries div.info h1 a[href]", &[("", "href")], 2)?;
        let source = if let Some(row) = parent.first() {
            let url = web::field(row, 0).and_then(arabic::url).ok_or(Failure::Permission)?;
            if parent.len() != 1 || url == format!("{}/{path}", Self::BASE) {
                return Err(Failure::Stale);
            }
            Some(web::fetch::<Self>(&url)?)
        } else {
            None
        };
        let mut groups = arabic::Episodes::default();
        for row in web::rows(
            source.as_deref().unwrap_or(html),
            "article.postEp",
            &[("a", "href"), ("div.title", ""), ("div.episodeNum span:last-child", "")],
            512,
        )? {
            let Some(href) = web::field(&row, 0) else { continue };
            let title = web::field(&row, 1).unwrap_or_default();
            let Some(number) = web::field(&row, 2).and_then(arabic::digits) else { continue };
            groups.add(href, title, web::ordinal(title, &["الموسم", "موسم"]), number)?;
        }
        Ok(groups.finish())
    }

    fn playable(target: &str) -> bool {
        let Ok(path) = arabic::expand(target) else { return false };
        let Some(path) = web::form_value(&path) else { return false };
        path.starts_with("movies/") || path.starts_with("episode/") || path.starts_with("episodes/")
            || path.contains("-الحلقة-") || path.contains("-episode-")
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        let path = arabic::expand(target)?;
        if req.extraction()?.1.is_some() || Self::kind(&path)? != edition.work_kind {
            return Err(Failure::Permission);
        }
        let url = format!("{}/{path}", Self::BASE);
        let entry = player(&web::fetch::<Self>(&url)?)?;
        if entry == url { return Err(Failure::Stale); }
        let body = web::fetch::<Self>(&entry)?;
        let files = sites::servers(&body, sites::ListPage::Qeseh)?;
        sites::registered(req, edition, &entry, files)
    }
}

fn player(body: &str) -> Result<String> {
    let rows = web::rows(
        body,
        &format!("a.fullscreen-clickable[href]{}", arabic::PUBLIC),
        &[("", "href")], 2,
    )?;
    let [row] = rows.as_slice() else { return Err(Failure::Unavailable) };
    web::field(row, 0).and_then(arabic::url).ok_or(Failure::Permission)
}

fn cards(url: &str, page: Option<u32>) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let more = page.map(|n| arabic::more(&body, n)).transpose()?.unwrap_or(false);
    arabic::cards(
        &body, if page.is_some() { "article.post, article.postEp" } else { "article.post" },
        &[("a", "href"), ("a div.title", ""), ("img", "data-src"), ("img", "src"), ("", "")],
        more,
    )
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
