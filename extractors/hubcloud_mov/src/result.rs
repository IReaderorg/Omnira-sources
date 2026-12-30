// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep direct tracks for this item when one sibling is unusable. No
//! caller receives a raw filename or an unreviewed navigation URL.
//! Deferred choices remain individually gated when mixed with clear files.
use super::{
    controls::{Collection, Entry, View, excluded},
    mediafire, reference,
    services::{self, Service},
};
use omnira_regional_video::{
    episode, media,
    players::pixeldrain,
    routing,
    web::{self, Result},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    templates::media::Edition,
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
            &format!("mf-{}", reference::identity(url)),
            "video",
            mediafire::LABEL,
            mediafire::SERVICE,
            &asset,
        )
        .ok()?;
        track.server = Some(mediafire::LABEL.to_owned());
        track.seekable = true;
        return Some(track);
    }
    services::km_route(url)
        .or_else(|| {
            [Service::FourShared, Service::Vidoza, Service::Videzz]
                .into_iter()
                .find(|v| v.code(url).is_some())
        })?
        .proposed(url)
        .ok()
}

fn listed_service(site: reference::Site, entry: &Entry) -> Option<Track> {
    if let Some(files) = pixeldrain::registered(&entry.url) {
        if site.family != reference::Family::Hub || entry.file != Some("PixelDrain") {
            return None;
        }
        return files.proposed(&entry.url, entry.mime.as_deref()?);
    }
    if site.family == reference::Family::Hub
        && site.origin.starts_with("https://hubcloud.")
        && entry.file.is_none()
        && entry.next.is_none()
        && services::public_player_origin(&entry.url)
    {
        if entry.text.to_ascii_lowercase().contains("gofile") {
            return None;
        }
        // This page has no authority to relabel the work as an anime
        // or series, or issue a request to the chosen player itself.
        return services::public_player(&entry.url);
    }
    service(&entry.url)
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
    web::route(path).is_ok()
        && !excluded(path)
        && !path.split('/').any(|s| {
            matches!(
                s.to_ascii_lowercase().as_str(),
                "redirect"
                    | "verify"
                    | "token"
                    | "checkout"
                    | "captcha"
                    | "admin"
                    | "callback"
                    | "pay"
                    | "bot"
                    | "api"
                    | "signin"
                    | "r"
                    | "out"
                    | "link"
                    | "go"
            )
        })
}

fn rendition(origin: &str, entry: &Entry, names: [&str; 2], label: &str) -> Option<Track> {
    let [name, fallback] = names;
    let url = entry.url.as_str();
    if url.contains('?')
        || excluded(name)
        || excluded(url)
        || excluded(&entry.text)
        || pixeldrain::registered(url).is_some()
    {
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
    let quality = file_q
        .or(label_q)
        .or_else(|| media::quality(name))
        .or_else(|| media::quality(fallback));
    let mut language = media::audio_hint(&format!("{} {location}", entry.text));
    if language == (None, false) {
        language = media::audio_hint(name);
    }
    if language == (None, false) {
        language = media::audio_hint(fallback);
    }
    let label = if label == "Direct" { origin } else { label };
    let mut track = media::video(url, mime, label, quality, None, language.0, &id)?;
    track.edition = language.1.then(|| "Multi Audio".to_owned());
    track.seekable = true;
    Some(track)
}

#[derive(Default)]
pub struct Results {
    tracks: Vec<Track>,
    seen: BTreeSet<String>,
    local: BTreeMap<(View, String), Option<episode::Coordinates>>,
    targets: Vec<Track>,
    offered: BTreeSet<String>,
    binding: episode::Coordinates,
    captions: BTreeMap<String, episode::Coordinates>,
}

impl Results {
    pub fn has_media(&self) -> bool {
        self.tracks.iter().any(|t| t.kind == "video")
    }

    pub fn has_alternative(&self) -> bool {
        !self.targets.is_empty()
    }

    // No automatic selection between local controls. A repeated link with
    // conflicting episode evidence cannot be used as a continuation.
    pub fn continuation(&self) -> Option<(View, &str, episode::Coordinates)> {
        if self.has_media() || self.local.len() != 1 {
            return None;
        }
        let ((view, url), selected) = self.local.first_key_value()?;
        let evidence = episode::merge(self.binding, (*selected)?)?;
        Some((*view, url.as_str(), evidence))
    }

    pub fn add(&mut self, site: reference::Site, page: Collection, hint: &str) -> Result<()> {
        self.add_bound(site, page, hint, (None, None))
    }

    pub fn add_bound(
        &mut self,
        site: reference::Site,
        page: Collection,
        hint: &str,
        selected: episode::Coordinates,
    ) -> Result<()> {
        let Some(scope) = episode::merge(self.binding, selected)
            .and_then(|pos| episode::include(pos, hint))
            .and_then(|pos| episode::include(pos, &page.name))
        else {
            // A linked local listing changed episode. Keep any separately
            // identified peers, never attach the new listing to them.
            return if self.has_alternative() {
                Ok(())
            } else {
                Err(Failure::Stale)
            };
        };
        let title = if page.name.is_empty() {
            hint
        } else {
            &page.name
        };
        // Explicit child metadata wins. A neutral child title must not
        // erase the chosen directory's quality or audio language.
        let fallback = if crate::lookup::selected_controls() && !page.name.is_empty() {
            hint
        } else {
            ""
        };
        let mut binding = scope;
        let mut pending = Vec::new();
        let mut local = Vec::new();
        for entry in page.options {
            let Some(candidate) = episode::include(scope, &entry.text) else {
                continue;
            };
            let (track, evidence) = if !is_local(site.origin, &entry.url)
                && entry.language.is_none()
                && let Some(mut track) = listed_service(site, &entry)
            {
                media::describe_choice(&mut track, &entry.text, "Multi Audio");
                (track, candidate)
            } else if let Some(label) = entry.file
                && let Some(file) = episode::include(candidate, episode::filename(&entry.url))
                && let Some(track) = rendition(site.name, &entry, [title, fallback], label)
            {
                (track, file)
            } else {
                if let Some(view) = entry.next
                    && local_entry(site.origin, &entry.url, view)
                {
                    // A named directory can supply or contradict explicit
                    // coordinates. Bind them before issuing the second GET.
                    let candidate = if crate::lookup::selected_controls() {
                        let route = entry
                            .url
                            .split('?')
                            .next()
                            .unwrap_or_default()
                            .trim_end_matches('/');
                        let name = route.rsplit('/').next().unwrap_or_default();
                        let Some(bound) = episode::include(candidate, name) else {
                            continue;
                        };
                        bound
                    } else {
                        candidate
                    };
                    local.push(((view, entry.url), candidate));
                }
                continue;
            };
            if track.kind == "video" {
                // An unnumbered heading cannot bind a whole episode list.
                // Stage the complete listing before merging it into an
                // earlier, separately identified set of public mirrors.
                let Some(next) = episode::merge(binding, evidence) else {
                    return if self.has_alternative() {
                        Ok(())
                    } else {
                        Err(Failure::Stale)
                    };
                };
                binding = next;
            }
            pending.push((track, evidence));
        }
        self.binding = binding;
        for (key, evidence) in local {
            self.local
                .entry(key)
                .and_modify(|seen| *seen = seen.and_then(|pos| episode::merge(pos, evidence)))
                .or_insert(Some(evidence));
        }
        for (track, evidence) in pending {
            if let Some(asset) = &track.deferred_key {
                if self.offered.insert(asset.clone()) {
                    self.targets.push(track);
                }
            } else if let Some(url) = &track.url {
                if track.kind == "subtitle" {
                    if episode::merge(binding, evidence).is_none() {
                        continue;
                    }
                    self.captions.entry(track.key.clone()).or_insert(evidence);
                }
                if self.seen.insert(url.clone()) {
                    if self.tracks.len() == 64 {
                        return Err(Failure::InvalidResponse);
                    }
                    self.tracks.push(track);
                }
            }
        }
        // A preceding page may have named a subtitle before the video
        // itself supplied the missing episode. Never let a caption select it.
        self.tracks.retain(|track| {
            self.captions
                .get(&track.key)
                .is_none_or(|&evidence| episode::merge(binding, evidence).is_some())
        });
        Ok(())
    }

    pub fn finish(mut self, request: &Request, site: reference::Site) -> Result<Page> {
        self.tracks.extend(self.targets);
        routing::selected(request, Edition::video(), site.name, self.tracks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_fabricated_query_or_unapproved_page() {
        assert!(service("https://gdflix.io/file/Other_09?private=1").is_none());
        let root = "https://gdflix.io";
        assert!(local_entry(
            root,
            "https://gdflix.io/path/File09?type=2",
            View::Index
        ));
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
    fn local_continuation_keeps_button_coordinates_including_repeated_labels() {
        let listing = |text: &str| Entry {
            url: format!("{}/server/River09", crate::SITE.origin),
            text: text.into(),
            file: None,
            next: Some(View::Servers),
            mime: None,
            language: None,
        };
        let mut result = Results::default();
        let first = vec![listing("Season 2"), listing("Episode 3")];
        result
            .add(
                crate::SITE,
                Collection {
                    name: String::new(),
                    options: first,
                },
                "",
            )
            .unwrap();
        let (_, _, scope) = result.continuation().expect("one coherent server");
        assert_eq!(scope, (Some(2), Some(3)));
        let different = Collection {
            name: "S02E4".into(),
            options: Vec::new(),
        };
        assert!(matches!(
            result.add_bound(crate::SITE, different, "", scope),
            Err(Failure::Stale)
        ));
        result
            .add(
                crate::SITE,
                Collection {
                    name: String::new(),
                    options: vec![listing("Episode 4")],
                },
                "",
            )
            .unwrap();
        assert!(result.continuation().is_none());
    }

    #[test]
    fn a_mirror_or_sidecar_cannot_replace_the_selected_episode() {
        let entry = |ext: &str, file, number: u32| Entry {
            url: format!("https://cdn.example.org/quiet.S02E{number}.{ext}"),
            file: Some(file),
            text: "720p".into(),
            next: None,
            mime: None,
            language: (ext == "vtt").then(|| "en".to_owned()),
        };
        let mut result = Results::default();
        result
            .add(
                crate::SITE,
                Collection {
                    name: "Quiet S2E3".into(),
                    options: vec![
                        entry("mp4", "FSL", 3),
                        entry("mp4", "FSL", 4),
                        entry("vtt", "Caption", 4),
                        entry("vtt", "Caption", 3),
                    ],
                },
                "",
            )
            .expect("retained selection");
        assert_eq!(result.tracks.len(), 2);
        assert!(
            result
                .tracks
                .iter()
                .all(|t| t.url.as_deref().is_some_and(|v| v.contains("S02E3.")))
        );
        let next = Collection {
            name: "Quiet S2E4".into(),
            options: vec![entry("mp4", "FSL", 4)],
        };
        assert!(matches!(
            result.add(crate::SITE, next, "Quiet S2E3"),
            Err(Failure::Stale)
        ));
    }

    #[test]
    fn caption_order_cannot_select_an_episode_or_merge_a_mixed_second_listing() {
        let entry = |ext: &str, file, number: u32| Entry {
            url: format!("https://cdn.example.org/quiet.S02E{number}.{ext}"),
            file: Some(file),
            text: "720p".into(),
            next: None,
            mime: None,
            language: (ext == "vtt").then(|| "en".to_owned()),
        };
        let mut result = Results::default();
        result
            .add(
                crate::SITE,
                Collection {
                    name: "Quiet".into(),
                    options: vec![
                        entry("vtt", "Caption", 4),
                        entry("mp4", "FSL", 3),
                        entry("vtt", "Caption", 3),
                    ],
                },
                "",
            )
            .expect("video selects the sidecar");
        assert_eq!(result.tracks.len(), 2);
        assert!(
            result
                .tracks
                .iter()
                .all(|t| t.url.as_deref().is_some_and(|v| v.contains("S02E3.")))
        );
        let mut ambiguous = Results::default();
        let collection = Collection {
            name: "Quiet".into(),
            options: vec![entry("mp4", "FSL", 3), entry("mp4", "FSL", 4)],
        };
        assert!(matches!(
            ambiguous.add(crate::SITE, collection, ""),
            Err(Failure::Stale)
        ));
        assert!(ambiguous.tracks.is_empty());
    }

    #[test]
    fn preserve_distinct_direct_mirrors_without_claiming_cookies_or_rights() {
        let mut e = Entry {
            next: None,
            file: Some("FSL"),
            text: "FSL Server".into(),
            url: "https://one.example.org/film.720p.mp4".into(),
            language: None,
            mime: None,
        };
        let a = rendition("HubCloud", &e, ["Hindi", ""], "FSL").expect("first file");
        e.url = e.url.replace("one.", "two.");
        let b = rendition("HubCloud", &e, ["Hindi", ""], "FSL").expect("second file");
        assert_ne!(a.key, b.key);
        assert_eq!(a.language.as_deref(), Some("hi"));
        assert!(a.seekable && !a.cast && !a.download);
        e.text = "FSL 1080p".into();
        assert!(rendition("HubCloud", &e, ["Hindi", ""], "FSL").is_none());
        e.url.push_str("?private=1");
        assert!(rendition("HubCloud", &e, ["Hindi", ""], "FSL").is_none());
    }
}
