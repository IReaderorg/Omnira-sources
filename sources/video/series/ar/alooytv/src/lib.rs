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
        web::info::<Self>(
            path,
            html,
            &[
                ("h1", ""),
                (".tab-content .col-md-9 p", ""),
                (".tab-content .col-md-3 img", "src"),
            ],
            None,
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let mut episodes = vec![];
        let buttons = web::rows(
            html,
            ".season a.btn-ep[href]",
            &[("", "href"), ("", "")],
            512,
        )?;
        if buttons.is_empty()
            && !web::rows(html, "video source[src]", &[("", "src")], 64)?.is_empty()
        {
            return web::film::<Self>(path, &Self::details(path, html)?.title);
        }
        for row in buttons {
            let (Some(url), Some(label)) = (web::field(&row, 0), web::field(&row, 1)) else {
                continue;
            };
            let number = label
                .split(|c: char| !c.is_ascii_digit())
                .rev()
                .find(|v| !v.is_empty())
                .and_then(|v| v.parse().ok());
            if let Some(ep) = web::episode::<Self>(url, label, number) {
                episodes.push(ep);
            }
        }
        Ok(episodes)
    }
}
fn cards(url: &str) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    web::catalog::<Registration>(
        &html,
        ".movie-container > div",
        &[
            (".movie-title h3 a", "href"),
            (".movie-title h3 a", ""),
            ("img.lazy", "data-src"),
            (".movie-title h3 a", "title"),
            ("img.lazy", "src"),
        ],
        false,
    )
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
