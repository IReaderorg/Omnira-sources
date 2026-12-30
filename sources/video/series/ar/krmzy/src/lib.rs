// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for cs-ar/Krmzy (also re-3arabi).
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
#[path = "../../../../multi/ar/fivetv/src/arabic.rs"]
pub mod arabic;
#[path = "../../../../multi/ar/egydead/src/sites.rs"]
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
    const ID: &'static str = "org.omnira.ar.krmzy";
    const KEY: &'static str = "krmzy";
    const NAME: &'static str = "Krmzy";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://krmzi.org";
    const INFO: &'static str =
        "تصفّح مسلسلات قرمزي واختر الحلقة لعرض الفيديو المنشور مباشرة على الموقع.";

    const LISTS: &'static [(&'static str, &'static str)] = &[("series", "جميع المسلسلات")];
    fn list(_: &str, n: u32) -> Result<BookPage> {
        let url = format!("{}/series-list/page/{n}", Self::BASE);
        cards(&url, "article.postEp", n)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        let encoded = web::query(&format!("{}/", Self::BASE), "s", q)?;
        let url = if n == 1 {
            encoded
        } else {
            let value = encoded
                .split_once("?s=")
                .map(|(_, s)| s)
                .filter(|s| !matches!(*s, "." | ".."))
                .ok_or(Failure::InvalidResponse)?;
            format!(
                "{}/search/{}/page/{n}/",
                Self::BASE,
                value.replace('+', "%20")
            )
        };
        cards(&url, "div.block-post", n)
    }
    fn kind(path: &str) -> Result<&'static str> {
        if matches!(
            path.split('/').next(),
            Some("series-list" | "page" | "search")
        ) {
            return Err(Failure::InvalidResponse);
        }
        Ok("series")
    }
    fn playable(path: &str) -> bool {
        Self::kind(path).is_ok()
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("div.info h1", ""),
                ("div.story", ""),
                ("meta[property='og:image']", "content"),
                ("h1", ""),
            ],
            None,
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let watch = web::rows(html, "a.fullscreen-clickable[href]", &[("", "href")], 1)?;
        if !watch.is_empty() {
            return web::film::<Self>(path, &Self::details(path, html)?.title);
        }
        let items = web::rows(
            html,
            "article.postEp",
            &[
                ("a", "href"),
                ("div.title", ""),
                ("div.episodeNum span:last-child", ""),
                ("a", "title"),
            ],
            512,
        )?;
        let mut entries = vec![];
        for row in items {
            let Some(url) = web::field(&row, 0) else {
                continue;
            };
            let title = web::field(&row, 1)
                .or_else(|| web::field(&row, 3))
                .unwrap_or_default();
            let number = web::field(&row, 2).and_then(|n| n.parse().ok());
            if let Some(ep) = web::episode::<Self>(url, title, number) {
                entries.push(ep);
            }
        }
        entries.reverse();
        Ok(entries)
    }
    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if req.extraction()?.1.is_some() || edition.work_kind != Self::kind(target)? {
            return Err(Failure::Permission);
        }
        let page = format!("{}/{target}", Self::BASE);
        let body = web::fetch::<Self>(&page)?;
        if web::rows(&body, "div.info h1", &[("", "")], 4)?.iter()
            .any(|row| web::field(row, 0).is_some_and(arabic::blocked))
        {
            return Err(Failure::Permission);
        }
        let rows = sites::controls(&body, "a.fullscreen-clickable[href]", "href")?;
        let [row] = rows.as_slice() else { return Err(Failure::Unavailable); };
        let raw = web::field(row, 0).ok_or(Failure::Unavailable)?;
        let url = web::direct_url(&page, raw).ok_or(Failure::Permission)?;
        if sites::routes::public_player_origin(&url)
            || omnira_regional_video::media::video(&url, None, Self::NAME, None, None, None, "").is_some()
        {
            return sites::registered(req, edition, &page, rows);
        }
        let entry = web::path::<Self>(&url).ok_or(Failure::Permission)?;
        if url == page || arabic::blocked(entry) { return Err(Failure::Stale); }
        let player = web::fetch::<Self>(&url)?;
        let files = sites::servers(&player, sites::ListPage::Krmzy)?;
        sites::registered(req, edition, &url, files)
    }
}
fn cards(url: &str, selector: &str, n: u32) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let next = !web::rows(
        &html,
        &format!("a[rel=next], a.next, a[href$='/page/{}/']", n + 1),
        &[("", "href")],
        32,
    )?
    .is_empty();
    web::catalog::<Registration>(
        &html,
        selector,
        &[
            ("a", "href"),
            ("div.title", ""),
            ("img", "src"),
            ("a", "title"),
        ],
        next,
    )
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);
