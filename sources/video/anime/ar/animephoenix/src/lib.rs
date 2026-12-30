// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for cs-ar/Anime-Phoenix and re-3arabi/Anime-Phoenix.
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use base64::{Engine, engine::general_purpose::STANDARD};
pub mod mirrors;

use omnira_regional_video::{media, routing};
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};
use omnira_source_sdk::{content::{Page, Request, Track}, templates::media::Edition};
use std::collections::BTreeSet;

struct Registration;
impl Web for Registration {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.ar.animephoenix";
    const KEY: &'static str = "animephoenix";
    const NAME: &'static str = "Anime Phoenix";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://anime-phoenix.com";
    const INFO: &'static str = "ابحث عن مسلسلات الأنمي وأفلامه وشاهد الحلقات المتاحة بروابط مباشرة.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "أحدث الحلقات"),
        ("series", "مسلسلات الأنمي"),
        ("movies", "أفلام الأنمي"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let tiles = match section {
            "latest" => "main.FJ-Phoenix-Anastasia-Latest a.FJ-Phoenix-Anastasia-EpCard",
            "series" => "section.home-cols a.home-cols-card",
            "movies" => "section.FJ-Phoenix-Anastasia-Movies a.FJ-Phoenix-Anastasia-EpCard",
            _ => return Err(Failure::Unsupported),
        };
        let path = if n == 1 {
            String::new()
        } else {
            format!("page/{n}/")
        };
        let html = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        let next = !web::rows(
            &html,
            &format!("a.next, a[rel=next], a[href$='/page/{}/']", n + 1),
            &[("", "href")],
            16,
        )?
        .is_empty();
        web::catalog::<Self>(
            &html,
            tiles,
            &[
                ("", "href"),
                (".FJ-Phoenix-Anastasia-EpCard-Name, h3.home-cols-name", ""),
                ("img", "src"),
                ("", "title"),
                ("img", "data-src"),
            ],
            next,
        )
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Err(Failure::Unsupported);
        }
        let html = web::fetch::<Self>(&web::query(&format!("{}/search/", Self::BASE), "q", q)?)?;
        web::catalog::<Self>(
            &html,
            "div.FJ-episode-wrap",
            &[
                ("a.FJ-episode-img-box, a[href]", "href"),
                ("a.FJ-Phoenix-Anastasia-EpCard-Name", ""),
                ("img", "src"),
                ("a", "title"),
            ],
            false,
        )
    }
    fn kind(path: &str) -> Result<&'static str> {
        let (kind, name) = path
            .trim_end_matches('/')
            .split_once('/')
            .ok_or(Failure::InvalidResponse)?;
        if name.is_empty() {
            return Err(Failure::InvalidResponse);
        }
        match kind {
            "movies" => Ok("movie"),
            "animes" | "series" | "tvshows" | "episodes" => Ok("anime"),
            _ => Err(Failure::InvalidResponse),
        }
    }
    fn playable(path: &str) -> bool {
        (path.starts_with("episodes/") || path.starts_with("movies/")) && Self::kind(path).is_ok()
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("h1.FJ-Phoenix-Hero-Title,h1.FJ-CC-Title,h1", ""),
                (".FJ-Phoenix-Desc-Full", ""),
                (".FJ-Phoenix-Hero-Poster img", "src"),
                ("meta[property='og:title']", "content"),
                ("meta[property='og:image']", "content"),
            ],
            None,
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        if path.starts_with("movies/") {
            let title = Self::details(path, html)?.title;
            let buttons = web::rows(html, "a.FJ-Btn-Watch[href]", &[("", "href")], 8)?;
            let mut targets = BTreeSet::new();
            for row in &buttons {
                let Some(btn) = web::field(row, 0).and_then(web::path::<Self>) else {
                    continue;
                };
                if btn.trim_end_matches('/') == format!("{}/watch", path.trim_end_matches('/')) {
                    targets.insert(btn);
                }
            }
            if targets.len() > 1 {
                return Err(Failure::Stale);
            }
            if let Some(watch) = targets.first() {
                return web::film::<Self>(watch, &title);
            }
            if !web::rows(html, "a.server-link[data-server]", &[("", "name")], 64)?.is_empty() {
                return web::film::<Self>(path, &title);
            }
            return Err(Failure::Unavailable);
        }
        if path.starts_with("episodes/") {
            return web::film::<Self>(path, &Self::details(path, html)?.title);
        }
        let mut episodes = visible_episodes(html)?;
        if episodes.is_empty() {
            let url = format!("{}/{}/episodes/", Self::BASE, path.trim_end_matches('/'));
            episodes = visible_episodes(&web::fetch::<Self>(&url)?)?;
        }
        Ok(episodes)
    }

    fn selection(
        req: &Request,
        edition: Edition<'_>,
        target: &str,
    ) -> Result<Page> {
        if req.extraction()?.1.is_some() || Self::kind(target)? != edition.work_kind {
            return Err(Failure::Permission);
        }
        let html = web::fetch::<Self>(&format!("{}/{target}", Self::BASE))?;
        use omnira_source_sdk::host::html::Node;
        let mut tracks: Vec<Track> = Vec::new();
        let frames = routing::ROUTING.supported().then_some(edition);
        let doc = Node::parse(&html).map_err(|_| Failure::InvalidResponse)?;
        let nodes = doc.select("a.server-link[data-server]").map_err(|_| Failure::InvalidResponse)?;
        if nodes.len() > 64 { return Err(Failure::InvalidResponse); }
        for node in nodes {
            if !mirrors::public_control(&node) { continue; }
            let Some(end) = mirrors::reference::expiry(&node, None) else { continue };
            let Some(mut track) = node.attr("data-server").and_then(|s| control(&s, frames))
                else { continue };
            track.expires_at = track.expires_at.into_iter().chain(end).min();
            if let Some(old) = tracks.iter_mut().find(|old| old.key == track.key) {
                old.expires_at = old.expires_at.into_iter().chain(track.expires_at).min();
            } else {
                tracks.push(track);
            }
        }
        routing::selected(req, edition, Self::NAME, tracks)
    }
}
fn visible_episodes(html: &str) -> Result<Vec<Episode>> {
    let mut episodes = vec![];
    let mut seen = BTreeSet::new();
    let entries = web::rows(
        html,
        "div#episodesGrid a.FJ-episode-wrap, div.FJ-EpsGrid a, ul.episodes-list a",
        &[
            ("", "href"),
            (".FJ-Phoenix-Anastasia-EpCard-Name", ""),
            ("", "title"),
            ("", ""),
        ],
        768,
    )?;
    for row in entries {
        let Some(path) = web::field(&row, 0)
            .and_then(web::path::<Registration>)
            .filter(|p| p.starts_with("episodes/"))
        else {
            continue;
        };
        let Some(title) = web::field(&row, 1)
            .or_else(|| web::field(&row, 2))
            .or_else(|| web::field(&row, 3))
        else {
            continue;
        };
        let number = web::ordinal(title, &["الحلقة", "حلقة", "ep", "episode"])
            .or_else(|| title.split_whitespace().last()?.parse().ok());
        if let Some(ep) = web::episode::<Registration>(path, title, number)
            && seen.insert(path.to_owned())
        {
            episodes.push(ep);
        }
    }
    episodes.sort_by_key(|ep| ep.number.unwrap_or(u32::MAX));
    Ok(episodes)
}

// Only a literal URL or a single visible inline iframe. Embedded HTML is
// inspected as text by the SDK. Nothing executes and no frame is fetched.
fn frame(value: &str, edition: Edition<'_>) -> Option<Track> {
    if !value.trim_start().starts_with("<iframe") {
        return mirrors::reference::frame_for(value, edition);
    }
    let doc = omnira_source_sdk::host::html::Node::parse(value).ok()?;
    let nodes = doc.select("iframe").ok()?;
    let [node] = nodes.as_slice() else { return None };
    if !mirrors::public_control(node) { return None; }
    let mut track = mirrors::reference::frame_for(&node.attr("src")?, edition)?;
    track.expires_at = mirrors::reference::expiry(node, None)?;
    Some(track)
}

// The public control is a form-encoded JSON value in standard Base64.
fn control(data: &str, frames: Option<Edition<'_>>) -> Option<Track> {
    if data.len() > 8192 {
        return None;
    }
    let raw = STANDARD.decode(data).ok()?;
    let decoded = web::form_value(std::str::from_utf8(&raw).ok()?)?;
    let row: serde_json::Value = serde_json::from_str(&decoded).ok()?;
    if row.as_object()?.keys()
        .any(|key| !matches!(key.as_str(), "type" | "name" | "link" | "quality" | "id"))
    {
        return None;
    }
    let url = row["link"].as_str()?;
    let name = row["name"].as_str().and_then(media::label).unwrap_or(Registration::NAME);
    let quality = row["quality"].as_str().unwrap_or_default();
    if row["type"] == "iframe" {
        let mut track = frame(url, frames?)?;
        media::describe_choice(&mut track, &format!("{name} {quality}"), "Multi Audio");
        return Some(track);
    }
    if row["type"] != "direct" || mirrors::reference::named(url) {
        return None;
    }
    let site = url.strip_prefix("https://")?.split_once('/')?.0;
    if matches!(
        site.to_ascii_lowercase().as_str(),
        "drive.google.com" | "drive.usercontent.google.com" | "docs.google.com"
    ) {
        return None;
    }
    let height = media::quality(quality).or_else(|| media::quality(name));
    let (language, multi) = media::audio_hint(name);
    let mut track = media::video(url, None, name, height, None, language, "")?;
    if multi { track.edition = Some("Multi Audio".into()); }
    Some(track)
}

#[cfg(test)]
fn direct(data: &str) -> Option<Track> {
    control(data, None)
}

#[cfg(test)]
mod routing_tests {
    use super::*;

    #[test]
    fn registered_frame_requires_negotiation_and_an_ordinary_player_reference() {
        let row = r#"{"type":"iframe","name":"East 720p","link":"https://vidoza.net/embed-Example01.html"}"#;
        let code = STANDARD.encode(row);
        assert!(control(&code, None).is_none());
        let track = control(&code, Some(Edition::anime())).expect("explicit server");
        assert_eq!(track.deferred_key.as_deref(), Some("extract/org.omnira.en.vidozapublic/public1.Example01"));
        assert_eq!(track.label, "Vidoza 720p");
        let anime = STANDARD.encode(row.replace("vidoza.net/embed-Example01.html", "csst.online/embed/River07"));
        assert!(control(&anime, Some(Edition::anime())).is_some());
        assert!(control(&anime, Some(Edition::movie())).is_none());
        assert!(control(&anime, None).is_none());
        for bad in [
            row.replace("vidoza.net", "vidoza.net.evil.example"),
            row.replace("html", "html?alt=2"),
            row.replace("iframe", "script"),
            row.replace("\"type\"", "\"locked\":true,\"type\""),
        ] {
            assert!(control(&STANDARD.encode(bad), Some(Edition::anime())).is_none());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accept_ordinary_direct_json_and_refuse_embed_and_access_requirements() {
        let row = r#"%7B%22type%22%3A%22direct%22%2C%22name%22%3A%22East+720p%22%2C%22link%22%3A%22https%3A%2F%2Fmedia.example.test%2Fmain.m3u8%22%7D"#;
        let track = direct(&STANDARD.encode(row)).expect("direct stream");
        assert_eq!(track.server.as_deref(), Some("East 720p"));
        assert_eq!(track.label, "720p");
        assert!(track.adaptive && !track.download);
        for other in [
            row.replace("direct", "iframe"),
            row.replace("media.example.test", "drive.google.com"),
            row.replace("https", "http"),
            row.replace("main.m3u8", "view.html"),
            row.replace("%7D", "%2C%22drm%22%3Atrue%7D"),
        ] {
            assert!(direct(&STANDARD.encode(other)).is_none());
        }
        assert!(direct("%%invalid%%").is_none());
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
