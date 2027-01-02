// SPDX-License-Identifier: Apache-2.0
use super::Anime3rb;
use omnira_regional_video::{
    episode, media,
    players::public_hint,
    routing,
    web::{self, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure, content::Track, host::html::Node, templates::media::Edition,
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hasher},
};

#[path = "../../../../multi/id/indomax/src/controls.rs"]
pub mod controls;
#[path = "../../../../multi/id/indomax/src/player_reference.rs"]
pub mod reference;

fn excluded(text: &str) -> bool {
    !public_hint(text)
        || text.contains("للكبار")
        || text.split_whitespace().any(|s| {
            matches!(
                s.to_ascii_lowercase().as_str(),
                "vip" | "preview" | "premium" | "download" | "ad" | "trailer" | "private"
            )
        })
}

fn clear(url: &str) -> Option<&str> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    if url.len() > 4096
        || url.contains(['?', '#', '%', '@', '\\'])
        || url.matches("://").count() != 1
        || host.eq_ignore_ascii_case("vid3rb.com")
        || host.to_ascii_lowercase().ends_with(".vid3rb.com")
        || host.contains(':')
        || host.ends_with('.')
        || reference::named(url)
        || path.split('/').any(|s| {
            matches!(
                s.to_ascii_lowercase().as_str(),
                "" | "."
                    | ".."
                    | "download"
                    | "private"
                    | "preview"
                    | "ad"
                    | "ads"
                    | "trailer"
                    | "proxy"
                    | "vip"
                    | "premium"
                    | "drm"
                    | "embed"
                    | "player"
            )
        })
    {
        return None;
    }
    Some(host)
}

// Only an explicitly listed public player on the installed site can consume
// the second GET. A cross-origin iframe needs its own approved extractor.
fn same_site(url: &str) -> Option<&str> {
    let tail = url.strip_prefix(Anime3rb::BASE)?.strip_prefix('/')?;
    let (kind, id) = web::route(tail)
        .ok()?
        .trim_end_matches('/')
        .split_once('/')?;
    (matches!(kind, "player" | "embed") && !id.contains('/')).then_some(url)
}

fn height(label: &str) -> Option<u32> {
    media::quality(label).or_else(|| label.parse().ok().filter(|n| (1..=8192).contains(n)))
}

struct Candidates<'a> {
    edition: Edition<'a>,
    scope: episode::Coordinates,
    tracks: Vec<Track>,
    players: BTreeMap<String, Option<u64>>,
}

fn visible(row: &Node) -> bool {
    [
        "data-preview",
        "data-vip",
        "data-access",
        "data-config-key",
        "data-entitlement",
    ]
    .iter()
    .all(|k| row.attr(k).is_none())
        && ["title", "class", "aria-label", "label"]
            .iter()
            .all(|k| row.attr(k).is_none_or(|s| !excluded(&s)))
}

fn nodes(root: &Node, selector: &str, max: usize) -> Result<Vec<Node>> {
    let rows = root
        .select(selector)
        .map_err(|_| Failure::InvalidResponse)?;
    if rows.len() > max {
        return Err(Failure::InvalidResponse);
    }
    Ok(rows)
}

fn scope(mut current: episode::Coordinates, row: &Node) -> Option<episode::Coordinates> {
    for attr in ["title", "label", "aria-label"] {
        if let Some(label) = row.attr(attr) {
            current = episode::include(current, &label)?;
        }
    }
    if let Some(ordinal) = row.attr("data-episode-number") {
        current = episode::merge(current, (None, Some(super::numbered(&ordinal)?)))?;
    }
    Some(current)
}

#[derive(Clone, Copy)]
struct Bound {
    coordinate: episode::Coordinates,
    end: Option<u64>,
}

impl Bound {
    fn control(self, node: &Node) -> Option<Self> {
        if !visible(node) {
            return None;
        }
        Some(Self {
            coordinate: scope(self.coordinate, node)?,
            end: reference::expiry(node, self.end)?,
        })
    }
}

impl Candidates<'_> {
    fn source(
        &mut self,
        page: &str,
        raw: &str,
        mime: Option<&str>,
        label: Option<&str>,
        bound: Bound,
    ) {
        let Some(url) = web::direct_url(page, raw) else {
            return;
        };
        let hint = label.unwrap_or_default();
        if excluded(hint) || !episode::agrees(bound.coordinate, &[hint, episode::filename(&url)]) {
            return;
        }
        if same_site(&url).is_some() {
            self.players
                .entry(url)
                .and_modify(|old| *old = (*old).into_iter().chain(bound.end).min())
                .or_insert(bound.end);
            return;
        }
        if reference::named(&url) {
            if routing::ROUTING.supported()
                && mime.is_none()
                && let Some(mut player) = reference::frame_for(&url, self.edition)
            {
                media::describe_choice(&mut player, hint, "Multi Audio");
                player.expires_at = bound.end;
                controls::add(&mut self.tracks, player);
            }
            return;
        }
        let Some(host) = clear(&url) else { return };
        if let Some(old) = self
            .tracks
            .iter_mut()
            .find(|t| t.url.as_deref() == Some(url.as_str()))
        {
            old.expires_at = old.expires_at.into_iter().chain(bound.end).min();
            return;
        }
        let mut descriptor = DefaultHasher::new();
        descriptor.write(host.as_bytes());
        let quality = height(hint).or_else(|| media::quality(episode::filename(&url)));
        let (language, multi) = media::audio_hint(hint);
        if let Some(mut track) = media::video(
            &url,
            mime,
            Anime3rb::NAME,
            quality,
            None,
            language,
            &descriptor.finish().to_string(),
        ) {
            if multi {
                track.edition = Some("Multi Audio".into());
            }
            track.expires_at = bound.end;
            if self.tracks.iter().any(|old| old.key == track.key) {
                descriptor.write(url.as_bytes());
                track
                    .key
                    .push_str(&format!(":mirror-{:016x}", descriptor.finish()));
            }
            controls::add(&mut self.tracks, track);
        }
    }

    fn inline(&mut self, page: &str, root: &Node, bound: Bound) -> Result<()> {
        let videos = nodes(root, &format!("video{}", controls::CLEAR), 16)?;
        if videos.len() > 1 {
            return Err(Failure::Unavailable);
        }
        if let [video] = videos.as_slice()
            && let Some(parent) = bound.control(video)
        {
            let sources = nodes(video, &format!("source[src]{}", controls::CLEAR), 63)?;
            let captions = nodes(
                video,
                &format!("track[src][srclang]{}", controls::CLEAR),
                63,
            )?;
            if sources.len() + captions.len() > 63 {
                return Err(Failure::InvalidResponse);
            }
            for row in std::iter::once(video).chain(&sources) {
                let Some(control) = parent.control(row) else {
                    continue;
                };
                let Some(raw) = row.attr("src") else { continue };
                let label = ["data-quality", "size", "label", "title"]
                    .iter()
                    .find_map(|name| row.attr(name));
                self.source(
                    page,
                    &raw,
                    row.attr("type").as_deref(),
                    label.as_deref(),
                    control,
                );
            }
            for row in captions {
                let Some(control) = parent.control(&row) else {
                    continue;
                };
                if !matches!(
                    row.attr("kind").as_deref(),
                    None | Some("subtitles" | "captions")
                ) {
                    continue;
                }
                let Some(lang) = row.attr("srclang") else {
                    continue;
                };
                if let Some(url) = row.attr("src").and_then(|s| web::direct_url(page, &s))
                    && clear(&url).is_some()
                    && !reference::named(&url)
                    && episode::agrees(control.coordinate, &[episode::filename(&url)])
                    && let Some(mut track) =
                        media::caption(&url, &lang, row.attr("type").as_deref())
                {
                    track.expires_at = control.end;
                    controls::add(&mut self.tracks, track);
                }
            }
        }
        // The URL is a proposal from the selected control. Never contact a
        // third-party player or follow a download endpoint from this module.
        let mut left = 64;
        for (selector, name) in [
            ("iframe[src]", "src"),
            ("frame[src]", "src"),
            ("[data-video-source]", "data-video-source"),
            ("[data-source]", "data-source"),
            ("[data-embed-url]", "data-embed-url"),
            ("[data-video-url]", "data-video-url"),
            ("[data-player-url]", "data-player-url"),
        ] {
            let selector = format!("{selector}{}:not(source):not(track)", controls::CLEAR);
            for row in nodes(root, &selector, left)? {
                left -= 1;
                let Some(control) = bound.control(&row) else {
                    continue;
                };
                let label = row.attr("data-quality").or_else(|| row.attr("title"));
                if let Some(raw) = row.attr(name) {
                    self.source(page, &raw, None, label.as_deref(), control);
                }
            }
        }
        Ok(())
    }

    fn parse(&mut self, page: &str, html: &str, end: Option<u64>) -> Result<()> {
        let root = Node::parse(html).map_err(|_| Failure::InvalidResponse)?;
        for header in nodes(&root, "h1", 4)? {
            let title = header.text();
            if excluded(&title) {
                return Err(Failure::Permission);
            }
            self.scope = episode::include(self.scope, &title).ok_or(Failure::Stale)?;
        }
        let bound = Bound {
            coordinate: self.scope,
            end,
        };
        self.inline(page, &root, bound)?;
        if !html.contains("<script") {
            return Ok(());
        }
        let mut left = 64;
        for row in nodes(&root, &format!("script:not([src]){}", controls::CLEAR), 64)? {
            if !matches!(row.attr("type").as_deref(), None | Some("text/javascript")) {
                continue;
            }
            let Some(control) = bound.control(&row) else {
                continue;
            };
            let Some(records) = published(&row.text()) else {
                continue;
            };
            if records.len() > left {
                return Err(Failure::InvalidResponse);
            }
            left -= records.len();
            for item in &records {
                if let Some((file, mime, label)) = fields(item) {
                    self.source(page, file, mime, label, control);
                }
            }
        }
        Ok(())
    }
}

// A complete JSON assignment only. No client code, dynamic expressions,
// protected object fields or URL reconstruction.
fn published(script: &str) -> Option<Vec<Value>> {
    if script.len() > 32768 {
        return None;
    }
    let (name, value) = script.trim().split_once('=')?;
    let name = name.trim();
    let name = ["const ", "let ", "var ", "window."]
        .iter()
        .find_map(|&s| name.strip_prefix(s))
        .unwrap_or(name)
        .trim();
    let value = value.trim();
    let json: Value = serde_json::from_str(value.strip_suffix(';').unwrap_or(value)).ok()?;
    match (name, json) {
        ("video_sources" | "videoSources" | "videos" | "sources", Value::Array(rows)) => Some(rows),
        (
            "video_url" | "videoUrl" | "player_url" | "playerUrl" | "embed_url" | "embedUrl",
            Value::String(raw),
        ) => Some(vec![serde_json::json!({"src":raw})]),
        _ => None,
    }
}

type File<'a> = (&'a str, Option<&'a str>, Option<&'a str>);

fn fields(row: &Value) -> Option<File<'_>> {
    let entry = row.as_object()?;
    let mut file = None;
    let mut label = None;
    let mut mime = None;
    for (key, value) in entry {
        match key.as_str() {
            "src" | "file" | "url" | "video_url" | "videoUrl" | "source" => {
                let next = value.as_str()?;
                if file.replace(next).is_some_and(|previous| previous != next) {
                    return None;
                }
            }
            "label" | "quality" | "resolution" | "name" => label = label.or_else(|| value.as_str()),
            "type" | "mime" | "mime_type" | "mimeType" => mime = Some(value.as_str()?),
            "premium" | "is_premium" | "isPremium" | "vip" if value.as_bool() == Some(false) => {}
            _ => return None,
        }
    }
    Some((file?, mime, label))
}

pub(super) fn selected(
    page: &str,
    html: &str,
    edition: Edition<'_>,
    scope: episode::Coordinates,
) -> Result<Vec<Track>> {
    let mut list = Candidates {
        edition,
        scope,
        tracks: vec![],
        players: BTreeMap::new(),
    };
    list.parse(page, html, None)?;
    // A single public local fallback may be opened under the original
    // approval. Its expiry is an upper bound on anything it offers.
    if !list
        .tracks
        .iter()
        .any(|t| t.kind == "video" && t.url.is_some())
        && list.players.len() == 1
    {
        let (player, end) = list.players.pop_first().ok_or(Failure::Unavailable)?;
        let body = web::fetch::<Anime3rb>(&player)?;
        list.parse(&player, &body, end)?;
    }
    if !list.tracks.iter().any(|t| t.kind == "video") {
        return Err(Failure::Unavailable);
    }
    Ok(list.tracks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn explicit_public_array_only() {
        let rows =
            published(r#"var video_sources = [{"src":"a.mp4","label":"720p","vip":false}];"#)
                .expect("literal sources");
        assert_eq!(fields(&rows[0]), Some(("a.mp4", None, Some("720p"))));
        assert!(fields(&json!({"file":"a.mp4","isPremium":true})).is_none());
        assert!(fields(&json!({"file":"a.mp4","license":"protected"})).is_none());
        assert!(fields(&json!({"src":"a.mp4","file":"b.mp4"})).is_none());
        assert!(published("let sources = render()").is_none());
    }

    #[test]
    fn downloads_and_unreviewed_players_stay_excluded() {
        for raw in [
            "https://media.example.org/download/2.mp4",
            "https://media.example.org/a.mp4?exp=123",
            "https://video.vid3rb.com/video/2.mp4",
        ] {
            assert!(clear(raw).is_none());
        }
        assert!(same_site("https://anime3rb.com/episode/7").is_none());
        assert!(same_site("https://anime3rb.com.example.org/player/7").is_none());
        assert!(same_site("https://anime3rb.com/player/7").is_some());
    }

    #[test]
    fn public_videzz_reference_keeps_its_exact_registered_identity() {
        let track =
            reference::frame_for("https://videzz.net/embed-River001.html", Edition::anime())
                .expect("public Videzz anime reference");
        assert_eq!(track.server.as_deref(), Some("Videzz"));
        assert_eq!(track.key, "videzz-River001");
        assert_eq!(
            track.deferred_key.as_deref(),
            Some("extract/org.omnira.en.videzzpublic/public1.River001")
        );
    }
}
