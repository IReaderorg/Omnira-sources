// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for cs-ar/Vodu (also re-3arabi).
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
use serde_json::Value;
use std::collections::BTreeSet;

mod movie;

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.vodu";
    const KEY: &'static str = "vodu";
    const NAME: &'static str = "Vodu";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://movie.vodu.me";
    const INFO: &'static str = "أفلام ومسلسلات فودو على الشبكات العراقية المدعومة. اختر الفيلم أو الحلقة لعرض الجودات والترجمات المتاحة.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "آخر المسلسلات"),
        ("arabic", "مسلسلات عربية"),
        ("turkish", "مسلسلات تركية"),
        ("asian", "دراما آسيوية"),
        ("anime", "مسلسلات أنمي"),
        ("featured", "مختارات"),
        ("movies", "أحدث الأفلام"),
        ("anime-movies", "أفلام أنمي"),
        ("arabic-movies", "أفلام عربية"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let path = match section {
            "latest" => "series",
            "arabic" => "category/4",
            "turkish" => "category/15",
            "asian" => "category/5",
            "anime" => "category/2",
            "featured" => "",
            "movies" => "movies",
            "anime-movies" => "category/9",
            "arabic-movies" => "category/7",
            _ => return Err(Failure::Unsupported),
        };
        cards(&format!("{}/{path}", Self::BASE), None)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        let url = web::query(&format!("{}/search", Self::BASE), "q", q)?;
        cards(
            &format!("{url}&sort=newest&sortBy=adddate&sortType=desc&p={n}"),
            Some(n + 1),
        )
    }
    fn kind(path: &str) -> Result<&'static str> {
        if path.starts_with("item/") && path.len() > 5 {
            Ok("series")
        } else if movie::item(path).is_some() {
            Ok("movie")
        } else {
            Err(Failure::InvalidResponse)
        }
    }
    fn playable(path: &str) -> bool {
        movie::item(path).is_some()
            || path.starts_with("play/episode/") && path.len() > "play/episode/".len()
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let mut details = web::info::<Self>(
            path,
            html,
            &[
                ("h1", ""),
                ("p.max-w-2xl", ""),
                ("div.w-32 img", "data-src"),
                ("meta[property='og:title']", "content"),
                ("div.w-32 img", "src"),
            ],
            None,
        )?;
        let posters = web::rows(
            html,
            "html",
            &[
                ("div.w-32 img, div[class~='aspect-[2/3]'] img", "data-src"),
                ("div.w-32 img, div[class~='aspect-[2/3]'] img", "src"),
                ("meta[property='og:image']", "content"),
                ("div.tv-hero img", "data-src"),
                ("div.tv-hero img", "src"),
            ],
            1,
        )?;
        if let Some(row) = posters.first() {
            details.cover_url = artwork(row, &[0, 1, 2, 3, 4]).or(details.cover_url);
        }
        Ok(details)
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        if movie::item(path).is_some() {
            movie::play(path, html)?;
            return web::film::<Self>(path, &Self::details(path, html)?.title);
        }
        // One DOM projection preserves the position of each panel and its links.
        let rows = web::rows(
            html,
            "div[id^='seasonPanel_'], div[id^='seasonPanel_'] a[href*='/play/episode/']",
            &[
                ("", "id"),
                ("", "href"),
                ("p.font-semibold", ""),
                ("", "data-locked"),
                ("", "data-premium"),
                ("", "data-auth"),
                ("", "data-subscription"),
                ("", "data-drm"),
                ("", "hidden"),
                ("", "disabled"),
                ("", "aria-disabled"),
                ("", "class"),
            ],
            1024,
        )?;
        panels(&rows)
    }
    fn load(target: &str, links: &mut Links) -> Result<()> {
        let url = if movie::item(target).is_some() {
            movie::player(target)?
        } else if Self::playable(target) {
            format!("{}/{target}", Self::BASE)
        } else {
            return Err(Failure::Permission);
        };
        player(&url, &web::fetch::<Self>(&url)?, links)
    }
}
fn artwork(row: &web::Row, fields: &[usize]) -> Option<String> {
    fields.iter().find_map(|i| {
        let raw = web::field(row, *i)?;
        if raw.contains(['?', '#', '\\']) || raw.split('/').any(|s| s == "..") {
            return None;
        }
        let url = web::direct_url(&format!("{}/", Registration::BASE), raw)?;
        url.strip_prefix(Registration::BASE)?.strip_prefix('/')?;
        Some(url)
    })
}

fn cards(url: &str, next: Option<u32>) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let selector = if url == format!("{}/", Registration::BASE) {
        "a[href*='/item/']"
    } else {
        "div.grid a[href*='/item/']"
    };
    let rows = web::rows(
        &html,
        selector,
        &[
            ("", "href"),
            ("p.truncate", ""),
            ("img", "src"),
            ("span.ui-chip", ""),
            ("img", "data-src"),
        ],
        512,
    )?;
    let mut page = web::empty();
    let mut seen = std::collections::BTreeMap::new();
    for row in rows {
        let (Some(raw), Some(title), Some(tag)) = (
            web::field(&row, 0),
            web::field(&row, 1),
            web::field(&row, 3),
        ) else {
            continue;
        };
        let Some(key) = movie::card(raw, tag) else {
            continue;
        };
        let movie_id = movie::item(&key);
        let item = movie_id.unwrap_or(&key);
        if let Some(was_movie) = seen.get(item) {
            if *was_movie != movie_id.is_some() {
                return Err(Failure::Stale);
            }
            continue;
        }
        if let Some(mut book) = web::item::<Registration>(&key, title, None) {
            book.cover_url = artwork(&row, &[4, 2]);
            seen.insert(item.to_owned(), movie_id.is_some());
            page.books.push(book);
        }
    }
    if let Some(next) = next
        && !page.books.is_empty()
    {
        page.has_next_page = !web::rows(
            &html,
            &format!("a[rel=next], ul.flex a[href$='p={next}']"),
            &[("", "href")],
            16,
        )?
        .is_empty();
    }
    Ok(page)
}
fn blocked(row: &web::Row) -> bool {
    row.iter().skip(3).take(7).any(Option::is_some)
        || web::field(row, 10).is_some_and(|text| text.eq_ignore_ascii_case("true"))
        || web::field(row, 11).is_some_and(|text| {
            text.split_ascii_whitespace()
                .any(|name| matches!(name, "locked" | "premium" | "disabled" | "hidden"))
        })
}

fn panels(rows: &[web::Row]) -> Result<Vec<Episode>> {
    let mut episodes = vec![];
    let mut ids = BTreeSet::new();
    let mut links = BTreeSet::new();
    let mut number = 0;
    let mut unavailable = false;
    for row in rows {
        if let Some(id) = web::field(row, 0).filter(|id| id.starts_with("seasonPanel_")) {
            if !ids.insert(id) {
                return Err(Failure::InvalidResponse);
            }
            number = 0;
            unavailable = blocked(row);
            continue;
        }
        if ids.is_empty() {
            return Err(Failure::InvalidResponse);
        }
        // Preserve the provider's episode positions even for hidden controls.
        number += 1;
        if unavailable || blocked(row) {
            continue;
        }
        let Some(url) = web::field(row, 1).and_then(web::path::<Registration>) else {
            continue;
        };
        if !links.insert(url) {
            return Err(Failure::Stale);
        }
        let title = web::field(row, 2)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("الحلقة {number}"));
        if let Some(mut entry) = web::episode::<Registration>(url, &title, Some(number)) {
            let season = ids.len() as u32;
            entry.season = Some((season, format!("الموسم {season}")));
            episodes.push(entry);
        }
    }
    Ok(episodes)
}
fn literal(html: &str, marker: &str, separator: char) -> Result<Option<Value>> {
    let mut selected = None;
    for tail in html.split(marker).skip(1) {
        let Some(raw) = tail
            .trim_start()
            .strip_prefix(separator)
            .map(str::trim_start)
        else {
            continue;
        };
        if !raw.starts_with(['[', '{', '"']) {
            continue;
        }
        let value =
            serde_json::Deserializer::from_slice(&raw.as_bytes()[..raw.len().min(128 * 1024)])
                .into_iter::<Value>()
                .next()
                .ok_or(Failure::InvalidResponse)?
                .map_err(|_| Failure::InvalidResponse)?;
        if selected.as_ref().is_some_and(|previous| previous != &value) {
            return Err(Failure::Stale);
        }
        selected = Some(value);
    }
    Ok(selected)
}
fn public_until(entry: &Value) -> Option<Option<u64>> {
    let fields = entry.as_object()?;
    if fields
        .iter()
        .any(|(key, value)| match key.to_ascii_lowercase().as_str() {
            "drm"
            | "license"
            | "encrypted"
            | "headers"
            | "locked"
            | "premium"
            | "protected"
            | "credentials"
            | "cookie"
            | "cookies"
            | "referer"
            | "token"
            | "requiressubscription"
            | "requireslogin"
            | "requiresauth"
            | "subscription"
            | "private"
            | "paid"
            | "geoblocked"
            | "authorization"
            | "requestheaders"
            | "isdrm"
            | "ispremium"
            | "isencrypted"
            | "restricted"
            | "trailer"
            | "istrailer" => !value.is_null() && value != false,
            "available" | "playable" => value != true && value != 1,
            _ => false,
        })
    {
        return None;
    }
    let mut end: Option<u64> = None;
    for key in ["expires", "expiresAt", "expires_at", "expiry"] {
        if let Some(v) = fields.get(key) {
            let t = v.as_u64().or_else(|| v.as_str()?.parse::<u64>().ok())?;
            if !(1..=253_402_300_799).contains(&t) {
                return None;
            }
            end = Some(end.map_or(t, |old| old.min(t)));
        }
    }
    Some(end)
}

fn subtitle_language(entry: &Value) -> Option<&str> {
    // The provider's unnamed subtitle track is Arabic. Never override a supplied language.
    if entry["lang_code"].is_null() && entry["label"].is_null() {
        return Some("ar");
    }
    ["lang_code", "label"].into_iter().find_map(|key| {
        let text = entry[key].as_str()?.trim();
        match text {
            "العربية" | "عربي" | "عربية" => Some("ar"),
            value if value.eq_ignore_ascii_case("arabic") => Some("ar"),
            value if value.eq_ignore_ascii_case("english") => Some("en"),
            _ => media::language(text),
        }
    })
}

fn player(page: &str, html: &str, links: &mut Links) -> Result<()> {
    let qualities = literal(html, "const qualitiesRaw", '=')?;
    // A nonempty map is authoritative even when every entry is restricted.
    if let Some(qualities) = qualities.filter(|v| !v.as_object().is_some_and(|map| map.is_empty()))
    {
        for (label, value) in qualities
            .as_object()
            .filter(|m| m.len() <= 32)
            .ok_or(Failure::InvalidResponse)?
        {
            let Some(end) = public_until(value) else {
                continue;
            };
            let Some(url) = value["url"].as_str().and_then(|s| web::direct_url(page, s)) else {
                continue;
            };
            let height = label
                .parse()
                .ok()
                .filter(|n| (1..=65536).contains(n))
                .or_else(|| media::quality(label));
            let (language, multi) = media::audio_hint(label);
            if let Some(mut video) = media::video(
                &url,
                value["type"].as_str(),
                Registration::NAME,
                height,
                None,
                language,
                if multi { "multi" } else { "" },
            ) {
                video.expires_at = end;
                if multi {
                    video.edition = Some("Multi Audio".into());
                }
                links.add(video)?;
            }
        }
    } else if let Some(Value::String(raw)) = literal(html, "const fallbackUrl", '=')?
        && let Some(url) = web::direct_url(page, &raw)
        && let Some(video) = media::video(&url, None, Registration::NAME, None, None, None, "")
    {
        links.add(video)?;
    }
    let subs = match literal(html, "buildSubtitleTracks", '(')? {
        Some(value) if !value.as_array().is_some_and(|items| items.is_empty()) => Some(value),
        _ => literal(html, "const subtitlesRaw", '=')?,
    };
    if let Some(subs) = subs {
        for sub in subs
            .as_array()
            .filter(|s| s.len() <= 32)
            .ok_or(Failure::InvalidResponse)?
        {
            let Some(url) = sub["path"].as_str().and_then(|s| web::direct_url(page, s)) else {
                continue;
            };
            if !sub["url"].is_null() && sub["url"] != sub["path"] {
                continue;
            }
            let Some(end) = public_until(sub) else {
                continue;
            };
            let Some(lang) = subtitle_language(sub) else {
                continue;
            };
            if let Some(mut track) = media::caption(&url, lang, sub["format"].as_str()) {
                track.expires_at = end;
                links.add(track)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seasons_have_distinct_targets_and_matching_subtitles() {
        let rows = vec![
            vec![Some("seasonPanel_a".into())],
            vec![None, Some("/play/episode/33".into())],
            vec![Some("seasonPanel_b".into())],
            vec![None, Some("/play/episode/41".into())],
        ];
        let items = panels(&rows).expect("grouped");
        assert_eq!(items[0].number, Some(1));
        assert_eq!(items[1].number, Some(1));
        assert_eq!(items[1].season.as_ref().map(|s| s.0), Some(2));
        let mut links = Links::default();
        player("",r#"const qualitiesRaw = {"720":{"url":"https://video.example.test/series.mp4"},"480":{"drm":true,"url":"https://video.example.test/locked.mp4"}}; buildSubtitleTracks([{"lang_code":"ar","path":"https://video.example.test/cc","format":"vtt"}])"#,&mut links).expect("tracks");
        let tracks = links
            .segment(
                omnira_source_sdk::templates::media::Edition::series(),
                "watch",
            )
            .expect("file")
            .tracks;
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].label, "720p");
        assert_eq!(tracks[1].format.as_deref(), Some("vtt"));
    }
}

omnira_source_sdk::export_extended_source!(Guest<movie::Catalogue, 5>);
