// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for cartoonyrepo/ConanAraby.
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use omnira_regional_video::media;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::templates::playback::Links;
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};
use std::collections::BTreeSet;

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.conanaraby";
    const KEY: &'static str = "conanaraby";
    const NAME: &'static str = "كونان بالعربي";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://conanaraby.com";
    const INFO: &'static str =
        "تصفّح حلقات كونان بحسب الموسم واختر حلقة متاحة للمشاهدة من مشغّل الموقع.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "حلقات كونان المدبلجة"),
        ("season4", "الموسم الرابع"),
        ("season11", "الموسم الحادي عشر"),
        ("film28", "الفيلم الثامن والعشرون"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Err(Failure::Unsupported);
        }
        let path = match section {
            "latest" => {
                "/anime/%d8%a7%d9%84%d9%85%d8%ad%d9%82%d9%82-%d9%83%d9%88%d9%86%d8%a7%d9%86-%d9%85%d8%af%d8%a8%d9%84%d8%ac-%d8%a8%d8%a7%d9%84%d8%b9%d8%b1%d8%a8%d9%8a%d8%a9/"
            }
            "season4" => "/anime/meitantei-conan/",
            "season11" => {
                "/anime/%d8%a7%d9%84%d9%85%d8%ad%d9%82%d9%82-%d9%83%d9%88%d9%86%d8%a7%d9%86-%d8%a7%d9%84%d8%ac%d8%b2%d8%a1-%d8%a7%d9%84%d8%ad%d8%a7%d8%af%d9%8a-%d8%b9%d8%b4%d8%b1-%d9%85%d8%af%d8%a8%d9%84%d8%ac/"
            }
            "film28" => {
                "/anime/%d9%81%d9%8a%d9%84%d9%85-%d8%a7%d9%84%d9%85%d8%ad%d9%82%d9%82-%d9%83%d9%88%d9%86%d8%a7%d9%86-28-%d9%88%d9%85%d8%b6%d8%a7%d8%aa-%d9%85%d9%86-%d8%a7%d9%84%d9%85%d8%a7%d8%b6%d9%8a-%d9%85%d8%af%d8%a8/"
            }
            _ => return Err(Failure::Unsupported),
        };
        let html = web::fetch::<Self>(&format!("{}{path}", Self::BASE))?;
        let mut page = web::empty();
        let mut keys = BTreeSet::new();
        for row in watch_rows(&html)? {
            let (Some(link), Some(title)) = (web::field(&row, 0), title(&row)) else {
                continue;
            };
            if let Some(item) = web::item::<Self>(link, &title, web::field(&row, 3))
                && keys.insert(item.key.clone())
            {
                page.books.push(item);
            }
        }
        Ok(page)
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Err(Failure::Unsupported);
        }
        let html = web::fetch::<Self>(&web::query(&format!("{}/", Self::BASE), "s", q)?)?;
        web::catalog::<Self>(
            &html,
            "article, .anime-card, .search-result",
            &[
                ("a[href]", "href"),
                ("h2,h3,.entry-title,.title", ""),
                ("img", "src"),
                ("a", "title"),
                ("img", "data-src"),
                ("a", ""),
            ],
            false,
        )
    }

    fn catalog_path(path: &str) -> Result<&str> {
        if web::route(path).is_ok() {
            return Ok(path);
        }
        let slug = path
            .strip_prefix("anime/")
            .ok_or(Failure::InvalidResponse)?
            .strip_suffix('/')
            .ok_or(Failure::InvalidResponse)?;
        if path.len() > 238
            || !slug.contains('%')
            || !slug
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'%'))
        {
            return Err(Failure::InvalidResponse);
        }
        let label = web::form_value(slug).ok_or(Failure::InvalidResponse)?;
        if !label.chars().any(|c| matches!(c, '\u{0621}'..='\u{064A}'))
            || !label
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
        {
            return Err(Failure::InvalidResponse);
        }
        Ok(path)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let path = path.trim_end_matches('/');
        if path
            .strip_prefix("anime/")
            .is_some_and(|s| !s.is_empty() && !s.contains('/'))
            || Self::playable(path)
        {
            Ok("anime")
        } else {
            Err(Failure::InvalidResponse)
        }
    }
    fn playable(path: &str) -> bool {
        path.trim_end_matches('/')
            .strip_prefix("watch/")
            .is_some_and(|s| !s.is_empty() && s != "page" && !s.starts_with("page/"))
            && web::route(path).is_ok()
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("h1.anime-title,h1.entry-title,h1,.show-title", ""),
                (".anime-synopsis p,.entry-content p,.description", ""),
                ("img.anime-poster,.anime-cover img,.wp-post-image", "src"),
                ("meta[property='og:title']", "content"),
                ("meta[property='og:image']", "content"),
            ],
            None,
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        if Self::playable(path) {
            return web::film::<Self>(path, &Self::details(path, html)?.title);
        }
        let mut episodes = vec![];
        let mut paths = BTreeSet::new();
        let mut page = html.to_string();
        for n in 1..=4 {
            for row in watch_rows(&page)? {
                let (Some(link), Some(title)) = (web::field(&row, 0), title(&row)) else {
                    continue;
                };
                let number = web::ordinal(&title, &["الحلقة", "حلقة", "episode", "ep"])
                    .or_else(|| title.parse().ok());
                if let Some(ep) = web::episode::<Self>(link, &title, number)
                    && paths.insert(ep.target.clone())
                {
                    episodes.push(ep);
                }
            }
            let rows = web::rows(
                &page,
                "a.next[href], .nav-links a[rel='next'][href]",
                &[("", "href")],
                4,
            )?;
            let Some(next) = rows.first().and_then(|row| web::field(row, 0)) else {
                break;
            };
            let target = next.strip_prefix(Self::BASE).unwrap_or(next);
            if target != format!("/{}/page/{}/", path.trim_end_matches('/'), n + 1)
                && target != format!("/{path}?page={}", n + 1)
            {
                return Err(Failure::Stale);
            }
            if n == 4 {
                return Err(Failure::InvalidResponse);
            }
            page = web::fetch::<Self>(&format!("{}{target}", Self::BASE))?;
        }
        episodes.sort_by_key(|ep| ep.number.unwrap_or(u32::MAX));
        Ok(episodes)
    }
    fn resolve(page: &str, html: &str, links: &mut Links) -> Result<()> {
        if !web::rows(html, "video", &[("", "id")], 8)?.is_empty() {
            return web::html5(page, html, Self::NAME, Self::PLAYER, links);
        }
        let rows = web::rows(
            html,
            "iframe[src*='video_url=']:not([hidden]):not([data-drm]):not([data-license]):not([data-encrypted]):not(.ad):not(.trailer)",
            &[("", "src"), ("", "title")],
            32,
        )?;
        let mut seen = BTreeSet::new();
        for row in rows {
            let Some(url) = web::field(&row, 0).and_then(video_url) else {
                continue;
            };
            let quality = web::field(&row, 1).and_then(media::quality);
            if let Some(video) = media::video(&url, None, Self::NAME, quality, None, None, "")
                && seen.insert(url)
            {
                links.add(video)?;
            }
        }
        if seen.is_empty() {
            return Err(Failure::Unavailable);
        }
        Ok(())
    }
}
fn watch_rows(html: &str) -> Result<Vec<web::Row>> {
    web::rows(
        html,
        "a[href*='/watch/']",
        &[("", "href"), ("", ""), ("", "title"), ("img", "src")],
        768,
    )
}
fn title(row: &web::Row) -> Option<String> {
    let name = web::field(row, 1)
        .unwrap_or_default()
        .replace("play_circle_filled", "");
    if name.trim().is_empty() {
        return web::field(row, 2).map(str::to_owned);
    }
    Some(name.trim().to_owned())
}

// Decode one public query field only. The iframe itself is never opened.
fn video_url(frame: &str) -> Option<String> {
    if frame.len() > 8192 || frame.contains(['#', '\\']) {
        return None;
    }
    let (path, query) = frame.split_once('?')?;
    let local = path
        .strip_prefix(Registration::BASE)
        .unwrap_or(path)
        .strip_prefix('/')?;
    if local.starts_with('/') || local.contains("..") || local.contains(':') {
        return None;
    }
    let mut source = None;
    for field in query.split('&') {
        let (key, value) = field.split_once('=')?;
        match key {
            "video_url" if source.is_none() => source = Some(web::form_value(value)?),
            "autoplay" | "controls" if matches!(value, "0" | "1" | "false" | "true") => {}
            _ => return None,
        }
    }
    source.filter(|url| url.starts_with("https://"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_watch_link_only_and_no_cross_site_frame() {
        let media = "https://media.example.test/first.m3u8";
        let frame = "/player?video_url=https%3A%2F%2Fmedia.example.test%2Ffirst.m3u8&autoplay=1";
        assert_eq!(video_url(frame).as_deref(), Some(media));
        for invalid in [
            format!("https://other.example.test{frame}"),
            format!("{frame}&video_url={media}"),
            format!("{frame}&access=1"),
            frame.replace("%3A", "%ZZ"),
            frame.replace("https", "http"),
        ] {
            assert!(video_url(&invalid).is_none());
        }
        assert!(Registration::catalog_path("anime/%D8%A8/").is_ok());
        assert!(Registration::catalog_path("anime/%D8%A8%2Fbad/").is_err());
        assert!(Registration::catalog_path("watch/%D8%A8/").is_err());
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>>);
