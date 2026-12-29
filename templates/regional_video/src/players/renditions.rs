// SPDX-License-Identifier: Apache-2.0
//! Convert a single clear player declaration to descriptors only. A
//! manifest, subtitle or another origin still needs host review.
use super::literal::{self, Entry, Layout, List};
use crate::{
    episode, media,
    web::{self, Result},
};
use omnira_source_sdk::{capabilities::Failure, content::Track};
use std::{
    collections::BTreeSet,
    hash::{DefaultHasher, Hasher},
};

pub(super) fn blocked(raw: &str) -> bool {
    raw.contains("18+")
        || raw
            .to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|s| {
                matches!(
                    s,
                    "adult"
                        | "xxx"
                        | "nsfw"
                        | "explicit"
                        | "private"
                        | "login"
                        | "trailer"
                        | "preview"
                        | "sample"
                        | "teaser"
                        | "ads"
                        | "premium"
                        | "session"
                        | "token"
                        | "signed"
                        | "protected"
                        | "locked"
                        | "password"
                        | "encrypted"
                        | "drm"
                        | "license"
                        | "widevine"
                        | "subscription"
                        | "account"
                )
            })
}

fn url(origin: &str, raw: &str) -> Option<String> {
    if raw.is_empty()
        || raw.len() > 2048
        || raw.starts_with("//")
        || blocked(raw)
        || raw.contains(['%', '?', '#', '@', '\\'])
        || raw.chars().any(|c| c.is_control() || c.is_whitespace())
        || raw.split('/').any(|p| matches!(p, "." | ".."))
    {
        return None;
    }
    if raw.starts_with("https://") {
        return Some(raw.into());
    }
    // JwPlayerHelper resolves public relative files at the player origin.
    if !origin.starts_with("https://") || raw.contains(':') || raw.starts_with("./") {
        return None;
    }
    Some(format!("{origin}/{}", raw.trim_start_matches('/')))
}

fn identity(url: &str) -> String {
    let mut hash = DefaultHasher::new();
    hash.write(url.as_bytes());
    format!("{:016x}", hash.finish())
}

fn height(value: &str) -> Option<u32> {
    media::quality(value).or_else(|| {
        value.trim().parse::<u32>().ok().filter(|n| {
            matches!(
                n,
                144 | 240 | 360 | 480 | 540 | 576 | 720 | 1080 | 1440 | 2160 | 4320
            )
        })
    })
}

use crate::media::player_language as language;

fn expiry(row: &Entry<'_>) -> Option<Option<u64>> {
    let value = match (row.get("expiresAt"), row.get("expires_at")) {
        (Some(_), Some(_)) => return None,
        (Some(s), None) | (None, Some(s)) => s,
        (None, None) => return Some(None),
    };
    let value = value.parse::<u64>().ok()?;
    (1..=253_402_300_799)
        .contains(&value)
        .then_some(Some(value))
}

pub(super) struct Player<'a> {
    pub(super) origin: &'a str,
    pub(super) name: &'a str,
    pub(super) layout: Layout,
    pub(super) scope: episode::Coordinates,
    pub(super) fallback_height: Option<u32>,
}

impl Player<'_> {
    pub(super) fn track(&self, row: &Entry<'_>, caption: bool) -> Option<Track> {
        let file = match (row.text("file"), row.text("src")) {
            (Some(file), None)
                if caption || matches!(self.layout, Layout::Jw | Layout::Secvideo) =>
            {
                file
            }
            (Some(file), None)
                if self.layout == Layout::Goodstream && file.starts_with("https://") =>
            {
                file
            }
            (None, Some(src)) if !caption && self.layout == Layout::Vidoza => src,
            (None, Some(src))
                if !caption && self.layout == Layout::Wibu && src.starts_with("https://") =>
            {
                src
            }
            _ => return None,
        };
        let file = url(self.origin, file)?;
        let name = episode::filename(&file);
        let label = row.text("label").unwrap_or_default();
        if label.len() > 256 || blocked(label) || !episode::agrees(self.scope, &[label, name]) {
            return None;
        }
        let mime = row.text("type");
        if row.get("type").is_some() && mime.is_none() {
            return None;
        }
        let id = identity(&file);
        let explicit = row
            .text("language")
            .or_else(|| row.text("lang"))
            .or_else(|| row.text("srclang"));
        let mut track = if caption {
            if !matches!(
                row.text("kind"),
                Some("captions" | "subtitles" | "caption" | "subtitle")
            ) {
                return None;
            }
            let lang = language(explicit.unwrap_or(label))?;
            let mut track = media::caption(&file, lang, mime)?;
            track.key.push_str(&format!(":{id}"));
            track
        } else {
            if row.get("kind").is_some() && row.text("kind") != Some("video") {
                return None;
            }
            let heights = [row.get("res"), row.get("height"), Some(label), Some(name)];
            let mut available = heights.into_iter().flatten().filter_map(height);
            let quality = available.next().or(self.fallback_height);
            if available.any(|n| Some(n) != quality) {
                return None;
            }
            let (hint, multi) = media::audio_hint(label);
            let tag = explicit.and_then(language).or(hint);
            let mut track = media::video(&file, mime, self.name, quality, None, tag, &id)?;
            track.seekable = true;
            if multi && tag.is_none() {
                track.edition = Some("Multi Audio".into());
            }
            track
        };
        track.expires_at = expiry(row)?;
        Some(track)
    }
}

/// A generic player title need not state the episode. Once an eligible
/// video does, every other quality must agree. A mismatched sidecar is
/// omitted without displacing the video. Never use a first-row guess to
/// choose between conflicting explicit episodes.
pub(super) fn same_item(
    scope: &mut episode::Coordinates,
    row: &Entry<'_>,
    track: &Track,
) -> Result<bool> {
    let file = track
        .url
        .as_deref()
        .map(episode::filename)
        .unwrap_or_default();
    let next = episode::include(*scope, row.text("label").unwrap_or_default())
        .and_then(|position| episode::include(position, file));
    if track.kind == "subtitle" {
        return Ok(next.is_some());
    }
    *scope = next.ok_or(Failure::Stale)?;
    Ok(true)
}

pub(super) fn collect(
    origin: &str,
    name: &str,
    layout: Layout,
    scope: episode::Coordinates,
    options: List<'_>,
) -> Result<Vec<Track>> {
    collect_scoped(origin, name, layout, scope, options).map(|(tracks, _)| tracks)
}

pub(super) fn collect_scoped(
    origin: &str,
    name: &str,
    layout: Layout,
    scope: episode::Coordinates,
    options: List<'_>,
) -> Result<(Vec<Track>, episode::Coordinates)> {
    let title = options.title.unwrap_or_default();
    if title.len() > 512 || blocked(title) {
        return Err(Failure::Permission);
    }
    let scope = episode::include(scope, title).ok_or(Failure::Stale)?;
    let player = Player {
        origin,
        name,
        layout,
        scope,
        fallback_height: options.fallback_height,
    };
    let mut selected = scope;
    let mut keys = BTreeSet::new();
    let mut files = Vec::new();
    for (rows, caption) in [(options.video, false), (options.captions, true)] {
        if caption && files.is_empty() {
            break;
        }
        for row in rows {
            if let Some(track) = player.track(&row, caption)
                && same_item(&mut selected, &row, &track)?
                && keys.insert(track.key.clone())
            {
                files.push(track);
            }
        }
    }
    Ok((files, selected))
}

/// Reject private, paid or non-playable pages before consulting options.
pub fn page_scope(body: &str) -> Result<episode::Coordinates> {
    let denied = concat!(
        "input[type=password],form[data-premium],form[action*='login'],.paywall,",
        "[data-private=true],[data-protected=true],[data-premium=true],",
        "video[data-drm],video[data-key],video[data-license],video[data-encrypted],",
        "video[data-headers],video[data-cookie],video[data-referer],",
        "meta[property='og:restrictions:age'],#vplayer[hidden],#vplayer[data-token]"
    );
    if !web::rows(body, denied, &[("", "id")], 1)?.is_empty() {
        return Err(Failure::Permission);
    }
    let mut scope = (None, None);
    for row in web::rows(body, "title, h1", &[("", "")], 6)? {
        let Some(title) = web::field(&row, 0) else {
            continue;
        };
        if blocked(title) {
            return Err(Failure::Permission);
        }
        scope = episode::include(scope, title).ok_or(Failure::Stale)?;
    }
    Ok(scope)
}

/// Called only within the selected service's anonymous, no-redirect GET.
/// The caller has already checked for private forms and denied responses.
pub fn tracks(
    origin: &str,
    name: &str,
    layout: Layout,
    scope: episode::Coordinates,
    document: &str,
) -> Result<Vec<Track>> {
    if !document.contains(layout.field()) {
        return Ok(Vec::new());
    }
    let mut chosen = None;
    let rows = super::declarations(document)?;
    for row in &rows {
        let Some(raw) = web::field(row, 0).filter(|s| s.contains(layout.field())) else {
            continue;
        };
        let options = match literal::parse(raw, layout) {
            Err(Failure::Unavailable) => continue,
            other => other?,
        };
        if chosen.replace(options).is_some() {
            return Err(Failure::InvalidResponse);
        }
    }
    match chosen {
        Some(options) => collect(origin, name, layout, scope, options),
        None => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(script: &str, layout: Layout) -> Result<Vec<Track>> {
        collect(
            "https://media.example.org",
            "Player",
            layout,
            (Some(1), Some(2)),
            literal::parse(script, layout)?,
        )
    }

    #[test]
    fn quality_expiration_and_captions_stay_with_the_same_public_video() {
        let options = read(r#"{sources:[
            {file:'/River.S1E2.720p.mp4', label:'Deutsch 720p', language:'de', expiresAt:1900000000},
            {file:'https://mirror.example.org/River.S1E2.720p.mp4', label:'720p'},
            {file:'/River.S1E3.1080p.mp4'},
            {file:'/different.mp4', label:'480p', res:720},
            {file:'/protected.mp4',drm:true},
            {file:'/unknown.html'},
        ],tracks:[
            {kind:'captions',file:'/River.S1E2.vtt',label:'English'},
            {kind:'captions',file:'/River.S1E3.vtt',label:'English'},
            {kind:'thumbnails',file:'/unrelated.vtt',label:'Hindi'}
        ]}"#, Layout::Jw).expect("usable controls");
        assert_eq!(options.len(), 3);
        assert_ne!(options[0].key, options[1].key);
        assert_eq!(options[0].language.as_deref(), Some("de"));
        assert_eq!(options[0].expires_at, Some(1_900_000_000));
        assert_eq!(options[2].language.as_deref(), Some("en"));
        assert!(
            options
                .iter()
                .all(|t| !t.cast && !t.download && t.deferred_key.is_none())
        );
    }

    #[test]
    fn a_generic_title_cannot_merge_two_episodes_or_attach_an_unrelated_sidecar() {
        let select = |script| {
            collect(
                "https://media.example.org",
                "Player",
                Layout::Jw,
                (None, None),
                literal::parse(script, Layout::Jw)?,
            )
        };
        let body = r#"{sources:[{file:'/River.S1E2.mp4'}],tracks:[
            {kind:'captions',file:'/other.S1E3.vtt',label:'English'},
            {kind:'captions',file:'/River.S1E2.srt',label:'English'}
        ]}"#;
        let choices = select(body).expect("video and matching subtitle");
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[1].format.as_deref(), Some("srt"));
        assert!(matches!(
            select("{sources:[{file:'/S1E2.mp4'},{file:'/S1E3.mp4'}]}"),
            Err(Failure::Stale)
        ));
    }

    #[test]
    fn no_caption_only_or_shifted_episode_success() {
        assert!(
            read(
                "{sources:[{file:'/login'}],tracks:[{kind:'captions',file:'/cc.vtt',label:'en'}]}",
                Layout::Jw
            )
            .expect("empty")
            .is_empty()
        );
        assert!(matches!(
            read(
                "{title:'S01E03',sourcesCode:[{src:'/ok.mp4'}]}",
                Layout::Vidoza
            ),
            Err(Failure::Stale)
        ));
    }
}
