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

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.vodu";
    const KEY: &'static str = "vodu";
    const NAME: &'static str = "Vodu";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://movie.vodu.me";
    const INFO: &'static str = "مسلسلات فودو على الشبكات العراقية المدعومة. اختر الموسم والحلقة لعرض الجودات والترجمات المتاحة.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "آخر المسلسلات"),
        ("arabic", "مسلسلات عربية"),
        ("turkish", "مسلسلات تركية"),
        ("asian", "دراما آسيوية"),
        ("anime", "مسلسلات أنمي"),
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
            _ => return Err(Failure::Unsupported),
        };
        series(&format!("{}/{path}", Self::BASE), None)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        let url = web::query(&format!("{}/search", Self::BASE), "q", q)?;
        series(
            &format!("{url}&sort=newest&sortBy=adddate&sortType=desc&p={n}"),
            Some(n + 1),
        )
    }
    fn kind(path: &str) -> Result<&'static str> {
        if path.starts_with("item/") && path.len() > 5 {
            Ok("series")
        } else {
            Err(Failure::InvalidResponse)
        }
    }
    fn playable(path: &str) -> bool {
        path.starts_with("play/episode/") && path.len() > "play/episode/".len()
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("h1", ""),
                ("p.max-w-2xl", ""),
                ("div.w-32 img", "src"),
                ("meta[property='og:title']", "content"),
                ("meta[property='og:image']", "content"),
            ],
            None,
        )
    }
    fn episodes(_: &str, html: &str) -> Result<Vec<Episode>> {
        // One DOM projection preserves the position of each panel and its links.
        let rows = web::rows(
            html,
            "div[id^='seasonPanel_'], div[id^='seasonPanel_'] a[href*='/play/episode/']",
            &[("", "id"), ("", "href"), ("p.font-semibold", "")],
            1024,
        )?;
        panels(&rows)
    }
    fn resolve(page: &str, html: &str, links: &mut Links) -> Result<()> {
        player(page, html, links)
    }
}
fn series(url: &str, next: Option<u32>) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let rows = web::rows(
        &html,
        "div.grid a[href*='/item/']",
        &[
            ("", "href"),
            ("p.truncate", ""),
            ("img", "src"),
            ("span.ui-chip", ""),
        ],
        512,
    )?;
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    for row in rows {
        let (Some(raw), Some(title), Some(tag)) = (
            web::field(&row, 0),
            web::field(&row, 1),
            web::field(&row, 3),
        ) else {
            continue;
        };
        // Movies have the same /item/ route. Keep this guest series-only so
        // passive requests can never assign a film an invented episode.
        if !tag.to_ascii_lowercase().contains("series") && !tag.contains("مسلسل") {
            continue;
        }
        if let Some(book) = web::item::<Registration>(raw, title, web::field(&row, 2))
            && seen.insert(book.key.clone())
        {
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
fn panels(rows: &[web::Row]) -> Result<Vec<Episode>> {
    let mut episodes = vec![];
    let mut ids = BTreeSet::new();
    let mut links = BTreeSet::new();
    let mut number = 0;
    for row in rows {
        if let Some(id) = web::field(row, 0).filter(|id| id.starts_with("seasonPanel_")) {
            if !ids.insert(id) {
                return Err(Failure::InvalidResponse);
            }
            number = 0;
            continue;
        }
        if ids.is_empty() {
            return Err(Failure::InvalidResponse);
        }
        number += 1;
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
fn player(page: &str, html: &str, links: &mut Links) -> Result<()> {
    if let Some(qualities) = literal(html, "const qualitiesRaw", '=')? {
        for (label, value) in qualities
            .as_object()
            .filter(|m| m.len() <= 32)
            .ok_or(Failure::InvalidResponse)?
        {
            if ["drm", "license", "encrypted", "headers", "locked"]
                .iter()
                .any(|key| value.get(key).is_some_and(|v| !v.is_null() && v != false))
            {
                continue;
            }
            let Some(url) = value["url"].as_str().and_then(|s| web::direct_url(page, s)) else {
                continue;
            };
            let height = label
                .parse()
                .ok()
                .filter(|n| (1..=65536).contains(n))
                .or_else(|| media::quality(label));
            if let Some(video) = media::video(
                &url,
                value["type"].as_str(),
                Registration::NAME,
                height,
                None,
                None,
                "",
            ) {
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
        Some(value) => Some(value),
        None => literal(html, "const subtitlesRaw", '=')?,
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
            let Some(lang) = sub["lang_code"].as_str().or_else(|| sub["label"].as_str()) else {
                continue;
            };
            if let Some(track) = media::caption(&url, lang, sub["format"].as_str()) {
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

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>>);
