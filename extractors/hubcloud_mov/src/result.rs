// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep direct tracks for this item when one sibling is unusable. No
//! caller receives a raw filename, an unreviewed navigation URL, or a
//! mixture of clear tracks and deferred server descriptors.
use super::{
    controls::{Collection, Entry, View, excluded},
    mediafire, reference,
    services::{self, Service},
};
use omnira_regional_video::{media, routing, web::{self, Result}};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    templates::{extractor, media::Edition, playback::Links},
};
use std::collections::{BTreeMap, BTreeSet};

pub fn service(url: &str) -> Option<Track> {
    if url.contains(['?', '#', '@', '\\', '%']) || excluded(url) {
        return None;
    }
    if let Some(file) = reference::proposed(url) {
        return Some(file);
    }
    if let Some(asset) = mediafire::asset(url) {
        let mut track = Track::extracted(
            &format!("mf-{}", reference::identity(url)), "video",
            mediafire::LABEL, mediafire::SERVICE, &asset,
        ).ok()?;
        track.server = Some(mediafire::LABEL.to_owned());
        track.seekable = true;
        return Some(track);
    }
    services::km_route(url).or_else(|| {
        [Service::FourShared, Service::Vidoza, Service::Videzz]
            .into_iter().find(|v| v.code(url).is_some())
    })?.proposed(url).ok()
}

pub fn is_local(origin: &str, url: &str) -> bool {
    url.strip_prefix(origin).is_some_and(|v| v.starts_with('/'))
}

fn local_entry(origin: &str, url: &str, stage: View) -> bool {
    let Some(path) = url.strip_prefix(origin).and_then(|v| v.strip_prefix('/')) else {
        return false;
    };
    // Only consume public, already-listed continuations. No generated
    // query, session state, form values, redirect handler or selected ID substitution.
    let path = match path.split_once('?') {
        Some((base, "type=1" | "type=2")) if stage == View::Index => base,
        Some(_) => return false,
        None if stage == View::Index => return false,
        None => path,
    };
    web::route(path).is_ok() && !excluded(path)
        && !path.split('/').any(|s| matches!(
            s.to_ascii_lowercase().as_str(),
            "redirect" | "verify" | "token" | "checkout" | "captcha" | "admin" | "callback"
                | "pay" | "bot" | "api" | "signin" | "r" | "out" | "link" | "go"
        ))
}

fn audio(raw: &str) -> (Option<&'static str>, Option<&'static str>) {
    let mut tag = None;
    for word in raw.split(|c: char| !c.is_ascii_alphanumeric()) {
        let next = match word.to_ascii_lowercase().as_str() {
            "dual" | "multi" => return (None, Some("Multi Audio")),
            "hindi" => "hi",
            "english" => "en",
            "tamil" => "ta",
            "telugu" => "te",
            "bengali" | "bangla" => "bn",
            "malayalam" => "ml",
            "japanese" => "ja",
            "korean" => "ko",
            "spanish" => "es",
            _ => continue,
        };
        if tag.is_some_and(|code| code != next) {
            return (None, Some("Multi Audio"));
        }
        tag = Some(next);
    }
    (tag, None)
}

fn rendition(origin: &str, entry: &Entry, name: &str, label: &str) -> Option<Track> {
    let url = entry.url.as_str();
    if url.contains('?') || excluded(name) || excluded(url) || excluded(&entry.text) {
        return None;
    }
    let mime = entry.mime.as_deref();
    let id = reference::identity(url);
    if label == "Caption" {
        let mut text = media::caption(url, entry.language.as_deref()?, mime)?;
        text.key.push_str(&format!(":{id}"));
        return Some(text);
    }
    let location = url.rsplit('/').next()?;
    let file_q = media::quality(location);
    let label_q = media::quality(&entry.text);
    if label_q.is_some() && file_q.is_some() && label_q != file_q {
        return None;
    }
    let quality = file_q.or(label_q).or_else(|| media::quality(name));
    let mut language = audio(&format!("{} {location}", entry.text));
    if language == (None, None) {
        language = audio(name);
    }
    let label = if label == "Direct" { origin } else { label };
    let mut track = media::video(url, mime, label, quality, None, language.0, &id)?;
    track.edition = language.1.map(str::to_owned);
    track.seekable = true;
    Some(track)
}

#[derive(Default)]
pub struct Results {
    tracks: Vec<Track>,
    seen: BTreeSet<String>,
    pub local: BTreeSet<(View, String)>,
    targets: BTreeMap<String, Track>,
}

impl Results {
    pub fn has_media(&self) -> bool {
        self.tracks.iter().any(|t| t.kind == "video")
    }

    pub fn single_service(&self) -> bool {
        self.targets.len() == 1 && self.local.is_empty()
    }

    pub fn add(&mut self, site: reference::Site, page: Collection, hint: &str) -> Result<()> {
        let title = if page.name.is_empty() { hint } else { &page.name };
        for entry in page.options {
            if let Some(label) = entry.file
                && let Some(track) = rendition(site.name, &entry, title, label)
            {
                if self.seen.insert(entry.url) {
                    if self.tracks.len() == 64 {
                        return Err(Failure::InvalidResponse);
                    }
                    self.tracks.push(track);
                }
                continue;
            }
            if is_local(site.origin, &entry.url) {
                if let Some(view) = entry.next
                    && local_entry(site.origin, &entry.url, view)
                {
                    self.local.insert((view, entry.url));
                }
                continue;
            }
            if entry.language.is_none() && let Some(track) = service(&entry.url)
                && let Some(asset) = track.deferred_key.as_ref()
            {
                self.targets.entry(asset.clone()).or_insert(track);
            }
        }
        Ok(())
    }

    pub fn finish(self, request: &Request, site: reference::Site) -> Result<Page> {
        let edition = Edition::video();
        if self.has_media() {
            return extractor::respond(request, |key, _| {
                let mut links = Links::default();
                for track in self.tracks {
                    links.add(track)?;
                }
                let segment = links.segment(edition, "renditions")?;
                let part = edition.part("selection", site.name, vec![segment]);
                Ok(edition.work(key, site.name, vec![part]).into())
            });
        }
        if !self.single_service() {
            return Err(Failure::Unavailable);
        }
        let track = self.targets.into_values().next().ok_or(Failure::Unavailable)?;
        routing::handoff(request, edition, track)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_fabricated_query_or_unapproved_page() {
        let root = "https://gdflix.io";
        assert!(local_entry(root, "https://gdflix.io/path/File09?type=2", View::Index));
        for (url, stage) in [
            ("https://gdflix.io/path/File09?type=3", View::Index),
            ("https://gdflix.io/path/File09?type=2", View::Cloud),
            ("https://gdflix.io/path/File09", View::Index),
            ("https://gdflix.io.invalid/path/File09", View::Cloud),
            ("https://gdflix.io/redirect/File09", View::Cloud),
            ("https://gdflix.io/admin/File09", View::Resume),
        ] {
            assert!(!local_entry(root, url, stage));
        }
    }

    #[test]
    fn preserve_distinct_direct_mirrors_without_claiming_cookies_or_rights() {
        let mut e = Entry {
            next: None, file: Some("FSL"), text: "FSL Server".into(),
            url: "https://one.example.org/film.720p.mp4".into(), language: None, mime: None,
        };
        let a = rendition("HubCloud", &e, "Hindi", "FSL").expect("first file");
        e.url = e.url.replace("one.", "two.");
        let b = rendition("HubCloud", &e, "Hindi", "FSL").expect("second file");
        assert_ne!(a.key, b.key);
        assert_eq!(a.language.as_deref(), Some("hi"));
        assert!(a.seekable && !a.cast && !a.download);
        e.text = "FSL 1080p".into();
        assert!(rendition("HubCloud", &e, "Hindi", "FSL").is_none());
        e.url.push_str("?private=1");
        assert!(rendition("HubCloud", &e, "Hindi", "FSL").is_none());
    }
}
