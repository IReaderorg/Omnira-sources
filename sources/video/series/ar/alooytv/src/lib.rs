// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for cs-ar/Alooytv (also re-3arabi).
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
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
    const ID: &'static str = "org.omnira.ar.alooytv";
    const KEY: &'static str = "alooytv";
    const NAME: &'static str = "AlooyTV";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://n.alooytv14.xyz";
    const INFO: &'static str = "مسلسلات على نطاق علوي تي في المحدد، مع عرض الحلقات المتاحة مباشرة.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "أحدث الحلقات"),
        ("ramadan-kleeji-2026", "رمضان خليجي"),
        ("ramadan-arabi-2026", "رمضان عربي"),
        ("turki", "مسلسلات تركية"),
        ("farisi", "مسلسلات فارسية"),
    ];
    fn list(id: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let suffix = match id {
            "latest" => "tv-series.html".into(),
            "ramadan-kleeji-2026" | "ramadan-arabi-2026" | "turki" | "farisi" => {
                format!("genre/{id}.html")
            }
            _ => return Err(Failure::Unsupported),
        };
        cards(&format!("{}/{suffix}", Self::BASE))
    }
    fn search(q: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        cards(&web::query(&format!("{}/search", Self::BASE), "q", q)?)
    }
    fn kind(path: &str) -> Result<&'static str> {
        if path.ends_with(".html") && !path.starts_with("genre/") && path != "tv-series.html" {
            Ok("series")
        } else {
            Err(Failure::InvalidResponse)
        }
    }
    fn playable(path: &str) -> bool {
        Self::kind(path).is_ok()
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let mut details = web::info::<Self>(
            path,
            html,
            &[("h1", ""), (".tab-content .col-md-9 p", "")],
            None,
        )?;
        let images = web::rows(
            html,
            ".tab-content .col-md-3 img",
            &[("", "data-src"), ("", "src")],
            1,
        )?;
        if let Some(row) = images.first() {
            details.cover_url = artwork(&format!("{}/{path}", Self::BASE), row);
        }
        Ok(details)
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let mut episodes = vec![];
        let buttons = web::rows(
            html,
            ".season a.btn-ep[href]",
            &[("", "href"), ("", "")],
            512,
        )?;
        if buttons.is_empty() {
            // Index only a player the selected resolver can actually use.
            let url = format!("{}/{path}", Self::BASE);
            let tracks = web::html5_tracks(&url, html, Self::NAME, Self::PLAYER)?;
            if !tracks.iter().any(|track| track.kind == "video") {
                return Err(Failure::Unavailable);
            }
            return web::film::<Self>(path, &Self::details(path, html)?.title);
        }
        for row in buttons {
            let (Some(url), Some(label)) = (web::field(&row, 0), web::field(&row, 1)) else {
                continue;
            };
            let number = web::ordinal(label, &["الحلقة", "حلقة", "episode", "ep"]).or_else(|| {
                label
                    .split(|c: char| !c.is_ascii_digit())
                    .rev()
                    .find(|v| !v.is_empty())
                    .and_then(|v| v.parse().ok())
            });
            if let Some(ep) = web::episode::<Self>(url, label, number) {
                episodes.push(ep);
            }
        }
        Ok(episodes)
    }
}
fn artwork(page: &str, row: &[Option<String>]) -> Option<String> {
    row.iter().flatten().find_map(|raw| {
        let src = raw.trim();
        if src.is_empty() || src.contains(['?', '#', '\\']) || src.split('/').any(|s| s == "..") {
            return None;
        }
        let url = web::direct_url(page, src)?;
        url.strip_prefix(Registration::BASE)?.strip_prefix('/')?;
        Some(url)
    })
}

fn cards(url: &str) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let mut page = web::empty();
    let mut seen = std::collections::BTreeSet::new();
    for row in web::rows(
        &html,
        ".movie-container > div",
        &[
            (".movie-title h3 a", "href"),
            (".movie-title h3 a", ""),
            (".movie-title h3 a", "title"),
            ("img", "data-src"),
            ("img", "src"),
        ],
        512,
    )? {
        let Some(href) = web::field(&row, 0) else {
            continue;
        };
        let Some(title) = web::field(&row, 1).or_else(|| web::field(&row, 2)) else {
            continue;
        };
        if let Some(mut item) = web::item::<Registration>(href, title, None)
            && seen.insert(item.key.clone())
        {
            item.cover_url = artwork(url, row.get(3..).unwrap_or_default());
            page.books.push(item);
        }
    }
    Ok(page)
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 5>);
