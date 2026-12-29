// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for cs-ar/Akwam (also re-3arabi).
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::templates::playback::Links;
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.akwam";
    const KEY: &'static str = "akwam";
    const NAME: &'static str = "Akwam";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://ak.sv";
    const INFO: &'static str =
        "تصفّح أفلام أكوام ومسلسلاته، واختر الحلقة من صفحة الموسم لعرض مصادر الفيديو المباشرة.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("movies", "أحدث الأفلام"),
        ("series", "أحدث المسلسلات"),
        ("movies-29", "أفلام عربية"),
        ("series-29", "مسلسلات عربية"),
        ("movies-30", "أفلام أجنبية"),
        ("series-30", "مسلسلات أجنبية"),
        ("movies-31", "أفلام هندية"),
        ("series-31", "مسلسلات هندية"),
        ("movies-32", "أفلام تركية"),
        ("series-32", "مسلسلات تركية"),
        ("movies-33", "أفلام آسيوية"),
        ("series-33", "مسلسلات آسيوية"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let path = if let Some((kind, number)) = section.split_once('-') {
            format!(
                "{kind}?section={number}&category=0&rating=0&year=0&language=0&formats=0&quality=0"
            )
        } else {
            section.to_string()
        };
        let mut url = format!("{}/{path}", Self::BASE);
        if n > 1 {
            url = web::query(&url, "page", &n.to_string())?;
        }
        cards(&url, Some(n + 1))
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        cards(
            &web::query(&format!("{}/search", Self::BASE), "q", q)?,
            None,
        )
    }
    fn kind(path: &str) -> Result<&'static str> {
        match path.split_once('/') {
            Some(("movie", value)) if !value.is_empty() => Ok("movie"),
            Some(("series", value)) if !value.is_empty() => Ok("series"),
            _ => Err(Failure::InvalidResponse),
        }
    }
    fn playable(target: &str) -> bool {
        target.starts_with("movie/") || target.starts_with("episode/")
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("h1.entry-title", ""),
                ("meta[name=description]", "content"),
                ("meta[property='og:image']", "content"),
            ],
            Some("div.font-size-16 a[href*='/genre/'], div.font-size-16 a[href*='/category/']"),
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        if Self::kind(path)? == "movie" {
            if web::rows(html, "a.link-show[href]", &[("", "href")], 32)?.is_empty() {
                return Err(Failure::Unavailable);
            }
            return web::film::<Self>(path, &Self::details(path, html)?.title);
        }
        let mut choices = vec![];
        for row in web::rows(
            html,
            "#series-episodes a[href*='/episode/']",
            &[("", "href"), ("h2", ""), ("", "")],
            1024,
        )? {
            let (Some(url), Some(title)) = (
                web::field(&row, 0),
                web::field(&row, 1).or_else(|| web::field(&row, 2)),
            ) else {
                continue;
            };
            let number = title
                .split(|c: char| !c.is_ascii_digit())
                .rev()
                .find(|s| !s.is_empty())
                .and_then(|s| s.parse().ok());
            if let Some(ep) = web::episode::<Self>(url, title, number) {
                choices.push(ep);
            }
        }
        choices.sort_by_key(|e| e.number.unwrap_or(u32::MAX));
        Ok(choices)
    }
    fn resolve(_: &str, html: &str, links: &mut Links) -> Result<()> {
        web::watch::<Self>(html, "a.link-show[href]", links)
    }
}
fn cards(url: &str, next: Option<u32>) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let more = if let Some(n) = next {
        !web::rows(
            &html,
            &format!("a[rel=next], .pagination a[href$='page={n}']"),
            &[("", "href")],
            32,
        )?
        .is_empty()
    } else {
        false
    };
    web::catalog::<Registration>(
        &html,
        "div.col-lg-auto.col-md-4.col-6",
        &[
            ("a", "href"),
            ("h3.entry-title a", ""),
            ("img", "data-src"),
            ("h3.entry-title", ""),
            ("img", "src"),
        ],
        more,
    )
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>>);
