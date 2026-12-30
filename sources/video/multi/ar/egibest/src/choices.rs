// SPDX-License-Identifier: Apache-2.0
//! Public player controls from cartoonyrepo bfdd4775. A registered
//! iframe is an independent proposal. It is never fetched here.
#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod services;
use omnira_regional_video::{
    media, routing,
    web::{self, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    templates::{media::Edition, playback::Links},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hash, Hasher},
};

pub fn quality(text: &str) -> Option<u32> {
    media::quality(text).or_else(|| match text.trim() {
        "240" | "360" | "480" | "576" | "720" | "1080" | "1440" | "2160" => {
            text.trim().parse().ok()
        }
        _ => None,
    })
}

// Projections end with data-quality, title, and visible text. A quality
// attribute must not hide a language, server name, or access restriction.
pub fn hints(row: &web::Row, start: usize) -> String {
    let mut label = web::field(row, start).unwrap_or_default().to_owned();
    if label.bytes().all(|b| b.is_ascii_digit()) && quality(&label).is_some() {
        label.push('p');
    }
    for hint in (start + 1..=start + 2).filter_map(|i| web::field(row, i)) {
        if !label.is_empty() {
            label.push(' ');
        }
        label.push_str(hint);
    }
    label
}

pub fn controls(selectors: &str) -> String {
    // Apply the exclusions before projection to every alternative. The host
    // accepts at most 512 selector bytes and twelve columns per HTML row.
    const CLEAR: &str = concat!(
        ":not([srcdoc]):not([data-cookie]):not([data-referer]):not([data-key])",
        ":not([data-password]):not([data-premium]):not([data-protected])",
        ":not([data-drm]):not([data-headers]):not([data-encrypted]):not([data-license])",
        ":not([hidden]):not([disabled]):not([data-preview]):not(.ad):not(.preview):not(.trailer)",
        ":not(video):not(video *):not([data-token]):not([data-signed]):not([data-auth])"
    );
    format!(":is({selectors}){CLEAR}")
}

#[derive(Default)]
pub struct Choices {
    pub direct: Links,
    files: BTreeSet<String>,
    labels: BTreeMap<String, BTreeSet<Option<u64>>>,
    mirrors: Vec<Track>,
    typed: Vec<(String, String)>,
}

impl Choices {
    pub fn inline<T: Web>(&mut self, page: &str, html: &str) -> Result<()> {
        // The shared player already checks cookie, DRM and header flags.
        // Decline controls with additional site-specific requirements.
        if !web::rows(
            html,
            ":is(video, video source, video track):is([data-token],[data-signed],[data-auth],[data-password],[data-preview],[disabled])",
            &[("", "id")],
            64,
        )?.is_empty() {
            return Ok(());
        }
        let mut tracks = match web::html5_tracks(page, html, T::NAME, T::PLAYER) {
            Ok(tracks) => tracks,
            // No single usable inline player. Independent public options
            // outside video elements are still eligible for their own review.
            Err(Failure::Unavailable) => return Ok(()),
            Err(reason) => return Err(reason),
        };
        tracks.retain(|t| {
            t.url.as_deref().is_some_and(|url| {
                !services::public_player_origin(url) && !url.contains(['?', '#', '%', '@', '\\'])
            })
        });
        // The caption belongs to this player, never a later unrelated server.
        if tracks.iter().any(|t| t.kind == "video") {
            for track in tracks {
                if track.kind == "video"
                    && let Some(url) = &track.url
                {
                    self.files.insert(url.clone());
                }
                self.direct.add(track)?;
            }
        }
        Ok(())
    }

    // A direct control may be repeated in the HTML and the static server
    // list. Keep its first key and distinguish a second clear file on the
    // same host even if the two controls name the same format and quality.
    pub fn offer(
        &mut self,
        url: &str,
        label: Option<&str>,
        file: impl FnOnce(&str, Option<u32>) -> Option<Track>,
    ) -> Result<()> {
        if label.is_some_and(|name| !omnira_regional_video::players::public_hint(name))
            || self.registered(url, label)
            || self.files.contains(url)
        {
            return Ok(());
        }
        let Some(mut track) = file(url, label.and_then(quality)) else {
            return Ok(());
        };
        let mut fingerprint = None;
        if let Some(name) = label.and_then(media::label) {
            for token in name.split_whitespace().filter(|s| quality(s).is_none()) {
                token
                    .to_ascii_lowercase()
                    .hash(fingerprint.get_or_insert_with(DefaultHasher::new));
            }
            let (language, multi) = media::audio_hint(name);
            let arabic = name
                .split(|c: char| !c.is_alphanumeric())
                .any(|s| s.eq_ignore_ascii_case("arabic") || matches!(s, "عربي" | "العربية"));
            if multi || arabic && language.is_some() {
                track.edition = Some("Multi Audio".into());
            } else {
                track.language = language.or(arabic.then_some("ar")).map(str::to_owned);
            }
        }
        // Ignore path rotation. Only an explicit, distinct server or language
        // can identify a second option on this host.
        let id = fingerprint.map(|hash| hash.finish());
        let names = self.labels.entry(track.key.clone()).or_default();
        if (id.is_none() && !names.is_empty()) || !names.insert(id) {
            return Ok(());
        }
        if names.len() > 1
            && let Some(id) = id
        {
            track.key.push_str(&format!(":mirror-{id:016x}"));
        }
        self.files.insert(url.to_owned());
        self.direct.add(track)?;
        Ok(())
    }

    // True also on a malformed URL for a known service. It must not
    // accidentally go to the player as if it were a direct file.
    pub fn registered(&mut self, url: &str, label: Option<&str>) -> bool {
        if !services::public_player_origin(url) {
            return false;
        }
        // These two registrations constrain the work kind. Wait for
        // the approved edition rather than recasting a film as a series.
        if url.len() <= 220
            && !url.contains(['?', '#', '@', '%', '\\'])
            && (url.starts_with("https://sendvid.com/") || url.starts_with("https://csst.online/"))
        {
            if self.typed.len() < 16 && !self.typed.iter().any(|(listed, _)| listed == url) {
                let name = label.filter(|s| s.len() <= 128).unwrap_or_default();
                self.typed.push((url.to_owned(), name.to_owned()));
            }
            return true;
        }
        if self.mirrors.len() < 16
            && let Some(mut track) = services::public_player(url)
            && !self
                .mirrors
                .iter()
                .any(|t| t.deferred_key == track.deferred_key)
        {
            if let Some(name) = label {
                media::describe_choice(&mut track, name, "Multi Audio");
            }
            self.mirrors.push(track);
        }
        true
    }

    fn tracks(mut self, edition: Edition<'_>) -> Result<Vec<Track>> {
        for (url, label) in self.typed {
            if let Some(mut track) = services::public_player_for(&url, edition)
                && !self
                    .mirrors
                    .iter()
                    .any(|old| old.deferred_key == track.deferred_key)
            {
                if self.mirrors.len() >= 16 {
                    return Err(Failure::InvalidResponse);
                }
                media::describe_choice(&mut track, &label, "Multi Audio");
                self.mirrors.push(track);
            }
        }
        let mut tracks = match self.direct.segment(edition, "renditions") {
            Ok(segment) => segment.tracks,
            Err(Failure::Unavailable) => vec![],
            Err(reason) => return Err(reason),
        };
        tracks.retain(|t| !t.url.as_deref().is_some_and(services::public_player_origin));
        if !tracks.iter().any(|t| t.kind == "video") {
            if self.mirrors.is_empty()
                || !routing::ROUTING.supported()
                || self.mirrors.len() > 1 && !routing::CHOICES.supported()
            {
                return Err(Failure::Unavailable);
            }
            // A discarded inline player's captions are not mirror captions.
            tracks.clear();
        }
        tracks.extend(self.mirrors);
        Ok(tracks)
    }

    pub fn available(self, kind: &str) -> Result<()> {
        let edition = match kind {
            "movie" => Edition::movie(),
            "series" => Edition::series(),
            "anime" => Edition::anime(),
            _ => return Err(Failure::Permission),
        };
        self.tracks(edition).map(|_| ())
    }

    pub fn selected<T: Web>(self, request: &Request, edition: Edition<'_>) -> Result<Page> {
        routing::selected(request, edition, T::NAME, self.tracks(edition)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_mirror_identity_uses_the_public_control_not_the_latest_path() {
        let select = |path: &str| {
            let mut offers = Choices::default();
            let file =
                |url: &str, height| media::video(url, None, "River", height, None, None, "site");
            for (url, name) in [
                ("https://media.example.org/one.mp4", "Arabic 720p"),
                ("https://media.example.org/one.mp4", "Duplicate 720p"),
                ("https://media.example.org/changing.mp4", "Arabic 720p"),
                (path, "English 720p"),
            ] {
                offers
                    .offer(url, Some(name), file)
                    .expect("accept clear option");
            }
            offers.tracks(Edition::movie()).expect("movie choices")
        };
        let first = select("https://media.example.org/two.mp4");
        let renewed = select("https://media.example.org/replaced.mp4");
        assert_eq!(first.len(), 2);
        assert_eq!(first[0].key, "video:River:mp4:720p::site");
        assert_eq!(first[0].language.as_deref(), Some("ar"));
        assert_eq!(first[1].language.as_deref(), Some("en"));
        assert_ne!(first[0].key, first[1].key);
        assert_eq!(first[1].key, renewed[1].key);
    }

    #[test]
    fn sendvid_is_an_explicit_series_choice_only() {
        let make = || {
            let mut offers = Choices::default();
            assert!(offers.registered("https://sendvid.com/embed/River456", None));
            let file = media::video(
                "https://media.example.org/story.mp4",
                None,
                "River",
                None,
                None,
                None,
                "file",
            )
            .expect("direct MP4 test track");
            offers
                .direct
                .add(file)
                .expect("add direct fallback before selecting a series");
            offers
        };
        let series = make()
            .tracks(Edition::series())
            .expect("series with direct and Sendvid choices");
        assert_eq!(series.len(), 2);
        assert_eq!(
            series[1].deferred_key.as_deref(),
            Some("extract/org.omnira.es.sendvid/e.River456")
        );
        assert_eq!(
            make()
                .tracks(Edition::movie())
                .expect("movie keeps the direct track")
                .len(),
            1
        );
        assert_eq!(
            make()
                .tracks(Edition::anime())
                .expect("anime keeps the direct track")
                .len(),
            1
        );
    }

    #[test]
    fn never_fall_back_to_a_file_for_a_recognized_player_or_lose_direct_video() {
        let mut choices = Choices::default();
        assert!(choices.registered("https://vidoza.net/unsafe.mp4", None));
        assert!(choices.mirrors.is_empty());
        assert!(!choices.registered("https://media.example.org/story.mp4", None));
        let track = media::video(
            "https://media.example.org/story.mp4",
            None,
            "River",
            Some(720),
            None,
            None,
            "one",
        )
        .expect("direct 720p MP4 track");
        choices
            .direct
            .add(track)
            .expect("retain direct video alongside mirrors");
        let video = "https://vidoza.net/embed-River107.html";
        assert!(choices.registered(video, Some("720p")));
        assert!(choices.registered(video, Some("duplicate")));
        assert!(choices.registered("https://videzz.net/embed-River107.html", None));
        let tracks = choices
            .tracks(Edition::movie())
            .expect("direct movie with two distinct mirrors");
        assert_eq!(tracks.len(), 3);
        assert!(tracks[0].url.is_some());
        assert_eq!(tracks[1].label, "Vidoza 720p");
        assert_ne!(tracks[1].deferred_key, tracks[2].deferred_key);
        assert!(tracks.iter().all(|t| !t.cast && !t.download));
    }
}
