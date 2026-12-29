// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{Channel, Players, Provider, title_valid};
use film_controls::{
    PASSIVE, coordinate::excluded, frames::local_page, services::public_player_origin,
};
use omnira_regional_video::{
    media, routing,
    web::{self, Result, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    templates::media::Edition,
};
use serde_json::Value;

#[derive(Default)]
struct Options {
    files: Vec<Track>,
    frames: Players,
    next: Option<String>,
}

pub(crate) fn audio(label: &str) -> Option<&'static str> {
    let text = label.to_lowercase();
    if text.contains("dual") || text.contains("multi") || text.contains("altyaz") {
        return None;
    }
    if text.contains("türkçe dublaj") || text.contains("turkce dublaj") {
        Some("tr")
    } else {
        media::audio_hint(label).0
    }
}

fn passive(record: &Value) -> bool {
    record["@type"].as_str() == Some("VideoObject")
        && record["name"].as_str().is_none_or(title_valid)
        && [
            "headers",
            "cookie",
            "cookies",
            "licenseUrl",
            "licenseKey",
            "referer",
            "authorization",
            "token",
            "trailer",
            "expires",
            "isBasedOnUrl",
        ]
        .iter()
        .all(|key| record[*key].is_null())
        && [
            "drm",
            "isEncrypted",
            "requiresSubscription",
            "requiresAuth",
            "isTrailer",
            "locked",
        ]
        .iter()
        .all(|key| record[*key].is_null() || record[*key].as_bool() == Some(false))
        && ["isAccessibleForFree", "isFamilyFriendly"]
            .iter()
            .all(|key| record[*key].is_null() || record[*key].as_bool() == Some(true))
}

fn video_object(html: &str) -> Result<Option<Value>> {
    let mut found = None;
    let metadata = rows(html, "script[type='application/ld+json']", &[("", "")], 32)?;
    for row in &metadata {
        let Some(raw) = field(row, 0).filter(|v| v.len() <= 48 * 1024) else {
            continue;
        };
        let Ok(data) = serde_json::from_str::<Value>(raw) else {
            continue;
        };
        if !passive(&data) {
            continue;
        }
        // Never join a second video object to the episode. Trailers, siblings
        // and recommendations are not evidence for this choice.
        if found.replace(data).is_some() {
            return Ok(None);
        }
    }
    Ok(found)
}

impl Options {
    fn add(&mut self, track: Track) {
        if self.files.len() >= 64 || track.url.is_none() || track.cast || track.download {
            return;
        }
        if let Some(same) = self.files.iter_mut().find(|other| {
            other.kind == track.kind && other.language == track.language && other.url == track.url
        }) {
            if let Some(t) = track.expires_at {
                same.expires_at = Some(same.expires_at.map_or(t, |v| v.min(t)));
            }
            return;
        }
        if !self.files.iter().any(|other| other.key == track.key) {
            self.files.push(track);
        }
    }

    fn reference<T: Provider>(
        &mut self,
        page: &str,
        raw: &str,
        label: &str,
        edition: Edition<'_>,
        audio_tag: Option<&str>,
        expires: Option<u64>,
    ) {
        let Some(url) = web::direct_url(page, raw) else {
            return;
        };
        if url == page
            || url.contains(['?', '#', '@', '\\'])
            || excluded(&url)
            || (!label.is_empty() && !title_valid(label))
        {
            return;
        }
        let Some((host, _)) = url.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
            return;
        };
        if public_player_origin(&url) {
            self.frames.push(&url, label, edition, expires);
            return;
        }
        let server = host.replace('.', "-");
        if let Some(mut track) = media::video(
            &url,
            None,
            T::NAME,
            media::quality(label),
            None,
            audio_tag.or_else(|| audio(label)),
            &server,
        ) {
            track.expires_at = expires;
            if media::audio_hint(label).1 {
                track.edition = Some("Multi Audio".into());
            }
            self.add(track);
        } else if expires.is_none() {
            if let Some(path) = local_page::<Channel<T>>(&url, "") {
                if path.split('/').any(|s| s == "embed") && self.next.is_none() {
                    self.next = Some(url);
                }
            } else {
                self.frames.push(&url, label, edition, None);
            }
        }
    }

    fn read<T: Provider>(&mut self, page: &str, html: &str, edition: Edition<'_>) -> Result<()> {
        let permitted_video = "video:not([data-headers]):not([data-referer]):not([data-key])";
        match web::html5_tracks(page, html, T::NAME, permitted_video) {
            Ok(controls) => {
                for track in controls {
                    let Some(file) = track.url.as_deref() else {
                        continue;
                    };
                    if !public_player_origin(file)
                        && !file.contains(['?', '#', '@'])
                        && !excluded(file)
                    {
                        self.add(track);
                    }
                }
            }
            Err(Failure::Unavailable) => {}
            Err(e) => return Err(e),
        }
        T::controls(html, edition, &mut self.frames)?;
        let selector = format!(
            "{}:not([srcdoc]):not(.ad):not(.trailer){PASSIVE}",
            T::IFRAMES
        );
        for row in rows(
            html,
            &selector,
            &[
                ("", "data-src"),
                ("", "src"),
                ("", "vdo-src"),
                ("", "title"),
                ("", "aria-label"),
            ],
            64,
        )?
        .into_iter()
        .take(T::FRAME_LIMIT)
        {
            let Some(raw) = [0, 1, 2]
                .into_iter()
                .filter_map(|i| field(&row, i))
                .find(|v| v.starts_with("https://") || v.starts_with('/'))
            else {
                continue;
            };
            let label = field(&row, 3)
                .or_else(|| field(&row, 4))
                .unwrap_or_default();
            self.reference::<T>(page, raw, label, edition, None, None);
        }
        if let Some(data) = video_object(html)? {
            let expiry = match data.get("expiresAt") {
                None => None,
                Some(time) => Some(
                    time.as_u64()
                        .filter(|n| (1..=253_402_300_799).contains(n))
                        .ok_or(Failure::InvalidResponse)?,
                ),
            };
            let audio = data["inLanguage"].as_str().and_then(media::language);
            let label = data["videoQuality"].as_str().unwrap_or("");
            for key in ["contentUrl", "embedUrl", "player_url", "embed_url"] {
                if let Some(raw) = data[key].as_str() {
                    self.reference::<T>(page, raw, label, edition, audio, expiry);
                }
            }
        }
        Ok(())
    }
}

// A numbered child is only a mirror when the page says so. Do not
// misrepresent the second half of a film as a complete second rendition.
fn mirror<T: Provider>(path: &str, html: &str) -> Result<Option<String>> {
    let selector = format!("a[href]{PASSIVE}");
    for row in rows(
        html,
        &selector,
        &[("", "href"), ("", ""), ("", "title")],
        512,
    )? {
        let Some(label) = field(&row, 1).or_else(|| field(&row, 2)) else {
            continue;
        };
        let folded = crate::normalize(label);
        if excluded(label)
            || !folded
                .split_whitespace()
                .any(|s| matches!(s, "sunucu" | "alternatif" | "server"))
        {
            continue;
        }
        let Some(link) = field(&row, 0).and_then(|s| local_page::<Channel<T>>(s, path)) else {
            continue;
        };
        let Some(suffix) = link
            .trim_end_matches('/')
            .strip_prefix(path.trim_end_matches('/'))
            .and_then(|s| s.strip_prefix('/'))
        else {
            continue;
        };
        if !suffix.is_empty()
            && suffix.len() <= 3
            && suffix.bytes().all(|b| b.is_ascii_digit())
            && !suffix.starts_with('0')
        {
            return Ok(Some(format!("{}/{link}", T::BASE)));
        }
    }
    Ok(None)
}

pub fn selected<T: Provider>(req: &Request, edition: Edition<'_>, path: &str) -> Result<Page> {
    let page = format!("{}/{}", T::BASE, T::playback_path(path)?);
    let html = web::fetch::<Channel<T>>(&page)?;
    let mut controls = Options::default();
    controls.read::<T>(&page, &html, edition)?;
    if controls.next.is_none() && T::HAS_ALTERNATIVES {
        controls.next = mirror::<T>(path, &html)?;
    }
    if let Some(url) = controls.next.take() {
        match web::fetch::<Channel<T>>(&url) {
            Ok(inner) => controls.read::<T>(&url, &inner, edition)?,
            Err(Failure::Removed | Failure::Unavailable | Failure::Network) => {}
            Err(e) => return Err(e),
        }
    }
    controls.files.extend(controls.frames.into_tracks());
    routing::selected(req, edition, T::NAME, controls.files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_metadata_is_not_license_or_server_authority() {
        assert_eq!(audio("Türkçe Dublaj 1080p"), Some("tr"));
        assert_eq!(audio("Türkçe Altyazılı"), None);
        for data in [
            serde_json::json!({"@type":"Trailer"}),
            serde_json::json!({"@type":"VideoObject","requiresSubscription":true}),
            serde_json::json!({"@type":"VideoObject","drm":true}),
            serde_json::json!({"@type":"VideoObject","name":"Fragman"}),
        ] {
            assert!(!passive(&data));
        }
    }
}
