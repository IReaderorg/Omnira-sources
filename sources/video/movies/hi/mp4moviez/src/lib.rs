// SPDX-License-Identifier: Apache-2.0
//! Mixed catalog. Export only the restricted registration, including
//! when the user selects a mainstream category within this source.
use omnira_regional_video::{
    Guest, media,
    web::{self, Episode, Hosted, Result, Web, field},
};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure},
    content::{Page, Request},
    discovery, preferences,
    protocol::{
        BookDetails, BookPage, ChapterPage, ChapterPageContent, FilterValue, Listing,
        SourceManifest,
    },
    templates::playback::Links,
};
use std::{
    collections::BTreeSet,
    hash::{DefaultHasher, Hasher},
};

struct Registration;

// Keep the host's source-level adult opt-in in force for every operation.
// The shared anonymous Web adapter has a fixed non-adult manifest.
#[derive(Default)]
struct Restricted(Guest<Hosted<Registration>, 4>);

impl Source for Restricted {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            nsfw: true,
            ..self.0.manifest()
        }
    }

    fn listings(&self) -> Vec<Listing> {
        self.0.listings()
    }

    fn get_book_list(
        &self,
        id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> std::result::Result<BookPage, String> {
        self.0.get_book_list(id, page, filters)
    }

    fn search(
        &self,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> std::result::Result<BookPage, String> {
        self.0.search(query, page, filters)
    }

    fn get_book_details(&self, key: &str) -> std::result::Result<BookDetails, String> {
        self.0.get_book_details(key)
    }

    fn get_chapters(
        &self,
        key: &str,
        page: Option<u32>,
    ) -> std::result::Result<ChapterPage, String> {
        self.0.get_chapters(key, page)
    }

    fn get_chapter_content(
        &self,
        key: &str,
    ) -> std::result::Result<Vec<ChapterPageContent>, String> {
        self.0.get_chapter_content(key)
    }
}

impl ExtendedSource for Restricted {
    fn capabilities(&self) -> Vec<Capability> {
        self.0.capabilities()
    }

    fn preferences(&self) -> Result<preferences::Schema> {
        self.0.preferences()
    }

    fn content(&self, request: &Request) -> Result<Page> {
        self.0.content(request)
    }

    fn resolve(&self, request: &Request) -> Result<Page> {
        self.0.resolve(request)
    }

    fn discovery(&self, request: &discovery::Request) -> Result<discovery::Response> {
        self.0.discovery(request)
    }
}

fn movie(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    !lower.contains("18+")
        && !lower.contains("18-plus")
        && !lower.split(|c: char| !c.is_ascii_alphanumeric()).any(|s| {
            matches!(
                s,
                "series"
                    | "season"
                    | "episode"
                    | "episodes"
                    | "ullu"
                    | "hot"
                    | "adult"
                    | "nsfw"
                    | "xxx"
                    | "unrated"
                    | "uncut"
                    | "erotic"
                    | "premium"
                    | "locked"
                    | "trailer"
                    | "teaser"
                    | "sample"
            ) || s.strip_prefix('s').is_some_and(|v| {
                let (season, episode) = v.split_once('e').unwrap_or((v, "0"));
                !season.is_empty()
                    && season.bytes().all(|b| b.is_ascii_digit())
                    && episode.bytes().all(|b| b.is_ascii_digit())
            })
        })
}

fn catalog(url: &str, listing: bool) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let mut out = web::empty();
    let mut keys = BTreeSet::new();
    for row in web::rows(
        &html,
        ".fl",
        &[("a", "href"), ("img", "alt"), ("img", "src")],
        256,
    )? {
        let (Some(href), Some(title)) = (field(&row, 0), field(&row, 1)) else {
            continue;
        };
        if movie(title)
            && let Some(item) = web::item::<Registration>(href, title, field(&row, 2))
            && keys.insert(item.key.clone())
        {
            out.books.push(item);
        }
    }
    out.has_next_page = listing
        && !out.books.is_empty()
        && !web::rows(&html, "a[href*='&p=']", &[("", "href")], 32)?.is_empty();
    Ok(out)
}

const CONTROLS: &str = concat!(
    "div[style='text-align:left;'] a[href]:not([onclick]):not([hidden])",
    ":not([data-drm]):not([data-key]):not([data-license]):not([data-encrypted])",
    ":not([data-referer]):not([data-cookie]):not([data-headers])",
    ":not(.locked,.premium,.disabled,[disabled],[data-locked],[data-premium],[aria-disabled=true],[download])",
    ":not(:is(.locked,.premium,.disabled,[disabled],[hidden],[data-locked],[data-premium],[data-drm],[data-license],[aria-disabled=true]) *)"
);

fn landing(path: &str, body: &str) -> Result<String> {
    let mut pages = BTreeSet::new();
    for row in web::rows(body, CONTROLS, &[("", "href")], 32)? {
        if let Some(route) = field(&row, 0).and_then(web::path::<Registration>)
            && route != path
            && movie(route)
            && (route.ends_with(".html") || !route.contains('.'))
        {
            pages.insert(route.to_owned());
        }
    }
    if pages.len() != 1 {
        return Err(Failure::Unavailable);
    }
    pages.pop_first().ok_or(Failure::Unavailable)
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.hi.mp4moviez";
    const KEY: &'static str = "mp4moviez";
    const NAME: &'static str = "Mp4Moviez";
    const LANG: &'static str = "hi";
    const BASE: &'static str = "https://www.mp4moviez.capital";
    const INFO: &'static str = "केवल वयस्कों के लिए। चुनी हुई फ़िल्मों के सीधे उपलब्ध वीडियो विकल्प।";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("popular", "बॉलीवुड की पुरानी फ़िल्में"),
        ("hollywood", "हॉलीवुड"),
        ("punjabi", "पंजाबी"),
        ("kannada", "कन्नड़"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let route = match section {
            "popular" => "22/bollywwood-old-movies.html",
            "hollywood" => "49/hollywood-all-movies.html",
            "punjabi" => "42/punjabi-movies-collection.html",
            "kannada" => "74/latest-kannada-movies.html",
            _ => return Err(Failure::Unsupported),
        };
        catalog(&format!("{}/{route}&p={n}", Self::BASE), true)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1
            || !movie(query)
            || !query
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/", Self::BASE), "q", query)?;
        let term = url
            .split_once("?q=")
            .ok_or(Failure::InvalidResponse)?
            .1
            .replace('+', "%20");
        catalog(&format!("{}/search/{term}.html", Self::BASE), false)
    }

    fn kind(path: &str) -> Result<&'static str> {
        if web::route(path)?.ends_with(".html") && !path.starts_with("search/") && movie(path) {
            return Ok("movie");
        }
        Err(Failure::Permission)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path,
            body,
            &[
                (".moviename", ""),
                (".description", ""),
                (".posterss", "src"),
            ],
            None,
        )?;
        if !movie(&info.title) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, body)?;
        landing(path, body)?;
        web::film::<Self>(path, &info.title)
    }

    fn playable(path: &str) -> bool {
        Self::kind(path).is_ok()
    }

    fn resolve(page: &str, body: &str, links: &mut Links) -> Result<()> {
        let path = web::path::<Self>(page).ok_or(Failure::Permission)?;
        Self::details(path, body)?;
        let route = landing(path, body)?;
        let url = format!("{}/{route}", Self::BASE);
        let files = web::fetch::<Self>(&url)?;
        let mut found = false;
        for row in web::rows(&files, CONTROLS, &[("", "href"), ("", "")], 32)? {
            let Some(src) = field(&row, 0).and_then(|v| web::direct_url(&url, v)) else {
                continue;
            };
            let label = field(&row, 1).unwrap_or_default();
            if src.contains(['?', '#'])
                || src.contains("links4mad.")
                || !movie(&src)
                || !movie(label)
            {
                continue;
            }
            let quality = media::quality(&src);
            let declared = media::quality(label);
            if quality.zip(declared).is_some_and(|(a, b)| a != b) {
                continue;
            }
            let (voice, multi) = media::audio_hint(label);
            let mut id = DefaultHasher::new();
            id.write(src.as_bytes());
            if let Some(mut track) = media::video(
                &src,
                None,
                "FastxMp4",
                quality.or(declared),
                None,
                None,
                &format!("{:x}", id.finish()),
            ) {
                track.language = voice.map(str::to_owned);
                if multi {
                    track.edition = Some("Multi Audio".into());
                }
                links.add(track)?;
                found = true;
            }
        }
        if found {
            Ok(())
        } else {
            Err(Failure::Unavailable)
        }
    }
}

omnira_source_sdk::export_extended_source!(Restricted);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_manifest_always_requires_explicit_adult_access() {
        let manifest = Restricted::default().manifest();
        assert!(manifest.nsfw);
        assert_eq!(manifest.id, Registration::ID);
    }
}
