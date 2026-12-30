// SPDX-License-Identifier: Apache-2.0
//! med1245/cartoonyrepo, QFilm.kt. The site publishes each watch ID as
//! an independent movie even in the series categories. Never infer seasons.
use omnira_regional_video::{
    Guest, Site, media,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::hash::{DefaultHasher, Hasher};

#[path = "../../../../multi/ar/egibest/src/choices.rs"]
pub mod choices;
use choices::Choices;

struct QFilm;

fn video_id(path: &str) -> Result<&str> {
    path.strip_prefix("watch.php?vid=")
        .filter(|v| (1..=64).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric()))
        .ok_or(Failure::InvalidResponse)
}

fn poster(row: &web::Row, fields: [usize; 2]) -> Option<String> {
    fields.into_iter().find_map(|i| {
        let src = web::field(row, i)?;
        if src.contains(['?', '#', '\\']) || src.split('/').any(|part| part == "..") {
            return None;
        }
        let url = web::direct_url(&format!("{}/", QFilm::BASE), src)?;
        url.strip_prefix(QFilm::BASE)?.strip_prefix('/')?;
        Some(url)
    })
}

fn cards(url: &str, paged: bool) -> Result<BookPage> {
    let html = web::fetch::<QFilm>(url)?;
    let more = paged
        && !web::rows(
            &html,
            "a[rel=next], .pagination li:last-child a",
            &[("", "href")],
            12,
        )?
        .is_empty();
    let mut page = web::empty();
    let mut seen = std::collections::BTreeSet::new();
    const WATCH: &str = "a[href*='watch.php?vid=']";
    for row in web::rows(
        &html,
        "div.thumbnail",
        &[
            (WATCH, "href"),
            (WATCH, "title"),
            ("img[data-echo]", "data-echo"),
            ("h3.caption", ""),
            ("img", "src"),
            ("img", "alt"),
        ],
        512,
    )? {
        let Some(id) = web::field(&row, 0)
            .and_then(web::path::<QFilm>)
            .and_then(|path| video_id(path).ok())
        else {
            continue;
        };
        let Some(title) = [1, 3, 5].into_iter().find_map(|i| web::field(&row, i)) else {
            continue;
        };
        if let Some(mut item) = web::item::<QFilm>(&format!("vid/{id}"), title, None)
            && seen.insert(item.key.clone())
        {
            item.cover_url = poster(&row, [2, 4]);
            page.books.push(item);
        }
    }
    page.has_next_page = more && !page.books.is_empty();
    Ok(page)
}

// Only explicit, unwrapped files use this branch. An advertised registered
// player is passed to its owner without contacting that site here.
fn public_file(src: &str) -> bool {
    src.len() <= 4096
        && src.starts_with("https://")
        && !src.contains(['?', '#', '\\', '%', '@'])
        && src.matches("://").count() == 1
        && !src[8..].split('/').any(|part| {
            matches!(
                part.to_ascii_lowercase().as_str(),
                "" | "." | ".." | "embed" | "proxy" | "trailer" | "ad" | "ads" | "preview" | "drm"
            )
        })
}

fn servers(id: &str) -> Result<Choices> {
    let mut offers = Choices::default();
    let page = format!("{}/embed.php?vid={id}", QFilm::BASE);
    let doc = web::fetch::<QFilm>(&page)?;
    let choices = web::rows(
        &doc,
        &format!(
            "{}:not([data-locked]):not([aria-disabled=true]):not(.locked)",
            choices::controls("option[value], iframe[src]")
        ),
        &[
            ("", "value"),
            ("", "src"),
            ("", "data-quality"),
            ("", "title"),
            ("", ""),
        ],
        64,
    )?;
    // Only a single clear, inline player may contribute its own captions.
    // Continue to the published server list even when that player is present.
    let restricted = !web::rows(&doc,
        ":is(video,video source,video track):is([data-headers],[data-preview],[data-locked],[aria-disabled=true],.locked)",
        &[("", "id")], 16)?.is_empty();
    if !restricted {
        offers.inline::<QFilm>(&page, &doc)?;
    } else if choices.is_empty() {
        return Err(Failure::Permission);
    }
    for row in choices {
        let Some(src) = web::field(&row, 0).or_else(|| web::field(&row, 1)) else {
            continue;
        };
        // Root-relative controls are files on this provider only. Never
        // reinterpret a protocol-relative or encoded third-party player.
        let local;
        let src = if src.starts_with('/') && !src.starts_with("//") && !src.contains(':') {
            local = format!("{}{src}", QFilm::BASE);
            &local
        } else {
            src
        };
        let label = choices::hints(&row, 2);
        offers.offer(src, Some(&label), |src, quality| {
            if !public_file(src) {
                return None;
            }
            let mut mirror = DefaultHasher::new();
            mirror.write(src.as_bytes());
            let quality = quality.or_else(|| {
                [4, 3]
                    .into_iter()
                    .filter_map(|n| web::field(&row, n))
                    .find_map(choices::quality)
            });
            media::video(
                src,
                None,
                QFilm::NAME,
                quality,
                None,
                None,
                &mirror.finish().to_string(),
            )
        })?;
    }
    Ok(offers)
}

impl Web for QFilm {
    const ID: &'static str = "org.omnira.ar.qfilm";
    const KEY: &'static str = "qfilm";
    const NAME: &'static str = "QFilm";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://a.qfilm.tv";
    const INFO: &'static str = "تصفّح الأفلام وصفحات المشاهدة العامة، مع روابط تشغيل مباشرة فقط.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("home", "الصفحة الرئيسية"),
        ("2026-movies", "أفلام 2026"),
        ("arabic-movies", "أفلام عربية"),
        ("indian-movies", "أفلام هندية"),
        ("foreign-movies", "أفلام أجنبية"),
        ("arabic-series", "مسلسلات عربية"),
        ("foreign-series", "مسلسلات أجنبية"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        match section {
            "home" if n == 1 => cards(&format!("{}/index.php", Self::BASE), false),
            "home" => Ok(web::empty()),
            key if Self::LISTS.iter().any(|(id, _)| *id == key) => cards(
                &format!("{}/category.php?cat={key}&page={n}", Self::BASE),
                true,
            ),
            _ => Err(Failure::Unsupported),
        }
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        cards(
            &web::query(&format!("{}/search.php", Self::BASE), "keywords", q)?,
            false,
        )
    }

    fn catalog_path(raw: &str) -> Result<&str> {
        if Self::playable(raw) {
            return Ok(raw);
        }
        video_id(raw).map(|_| raw)
    }

    fn kind(path: &str) -> Result<&'static str> {
        Self::catalog_path(path).map(|_| "movie")
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let mut details = web::info::<Self>(
            path,
            html,
            &[
                ("h1", ""),
                ("meta[name=description]", "content"),
                ("meta[itemprop=image]", "content"),
                ("title", ""),
                ("meta[property='og:image']", "content"),
            ],
            None,
        )?;
        let fields = web::rows(
            html,
            "html",
            &[
                ("h1", ""),
                ("meta[itemprop=image]", "content"),
                ("meta[property='og:image']", "content"),
            ],
            1,
        )?;
        if let Some(row) = fields.first() {
            if web::field(row, 0).is_none() {
                let title = details
                    .title
                    .trim_start_matches("مشاهدة فيلم")
                    .trim_end_matches("- كيو فيلم")
                    .trim();
                if !title.is_empty() {
                    details.title = title.to_owned();
                }
            }
            details.cover_url = poster(row, [1, 2]);
        }
        Ok(details)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        web::film::<Self>(path, &Self::details(path, html)?.title)
    }

    fn playable(target: &str) -> bool {
        target.strip_prefix("vid/").is_some_and(|s| {
            (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
        })
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if req.extraction()?.1.is_some() || edition.work_kind != "movie" || !Self::playable(target)
        {
            return Err(Failure::Permission);
        }
        servers(target.strip_prefix("vid/").ok_or(Failure::Permission)?)?
            .selected::<Self>(req, edition)
    }
}

// The identity path never goes on the wire. The public detail request
// carries the one selected ID as a query; it is reconstructed here only.
struct Watch;

fn watch(path: &str) -> Result<String> {
    let id = path
        .strip_prefix("vid/")
        .filter(|_| QFilm::playable(path))
        .ok_or(Failure::Permission)?;
    web::fetch::<QFilm>(&format!("{}/watch.php?vid={id}", QFilm::BASE))
}

impl Site for Watch {
    const ID: &'static str = QFilm::ID;
    const NAME: &'static str = QFilm::NAME;
    const LANG: &'static str = QFilm::LANG;
    const BASE: &'static str = QFilm::BASE;
    const INFO: &'static str = QFilm::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = QFilm::LISTS;
    const HTML: bool = true;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;

    fn kind(path: &str) -> Result<&'static str> {
        QFilm::playable(path)
            .then_some("movie")
            .ok_or(Failure::InvalidResponse)
    }

    fn list(id: &str, page: u32) -> Result<BookPage> {
        QFilm::list(id, page)
    }

    fn search(q: &str, page: u32) -> Result<BookPage> {
        QFilm::search(q, page)
    }

    fn details(path: &str) -> Result<BookDetails> {
        QFilm::details(path, &watch(path)?)
    }

    fn episodes(req: &Request) -> Result<Page> {
        QFilm::episode_page(req, &watch(&req.work_key)?)
    }

    fn links(req: &Request, handle: &str, key: &str) -> Result<Page> {
        if !handle.starts_with("builtin.qfilm.movie.") {
            return Err(Failure::Permission);
        }
        Hosted::<QFilm>::links(req, handle, key)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Watch, 5>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_direct_file_choices_can_carry_a_stable_mirror_key() {
        assert!(public_file("https://media.example.org/show.mp4"));
        for url in [
            "https://media.example.org/show.mp4?exp=7",
            "https://media.example.org/preview/show.mp4",
            "https://media.example.org/%2Fproxy/show.mp4",
            "https://media.example.org/embed/show.m3u8",
        ] {
            assert!(!public_file(url));
        }
    }

    #[test]
    fn one_opaque_id_is_the_entire_selection() {
        assert_eq!(video_id("watch.php?vid=A1b").unwrap(), "A1b");
        assert!(QFilm::playable("vid/A1b"));
        for value in ["", "../other", "q&vid=z", "%2f", "A1b/episode"] {
            assert!(video_id(&format!("watch.php?vid={value}")).is_err());
            assert!(!QFilm::playable(&format!("vid/{value}")));
        }
    }
}
