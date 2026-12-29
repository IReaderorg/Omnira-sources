// SPDX-License-Identifier: GPL-3.0-or-later
//! Convert only published frame URLs into independently reviewable choices.
use crate::player::audio;
use film_controls::{
    coordinate::excluded,
    frames::Frames,
    services::{public_player_for, public_player_origin},
};
use omnira_regional_video::media;
use omnira_source_sdk::{content::Track, templates::media::Edition};

#[derive(Default)]
pub struct Players(Vec<Track>);

impl Players {
    pub fn push(&mut self, url: &str, hint: &str, edition: Edition<'_>, expires: Option<u64>) {
        if hint.len() > 512
            || excluded(url)
            || excluded(hint)
            || url.contains(['?', '#', '@', '\\'])
        {
            return;
        }
        let mut track = if public_player_origin(url) {
            let Some(mut track) = public_player_for(url, edition) else {
                return;
            };
            media::describe_choice(&mut track, hint, "Multi Audio");
            track
        } else {
            // The existing collector also supports the Goodstream and
            // 4Shared public shapes. Never reclassify a rejected registered URL.
            let mut legacy = Frames::default();
            legacy.push(url, hint, edition.work_kind);
            let Some(track) = legacy.into_tracks().pop() else {
                return;
            };
            track
        };
        track.expires_at = expires;
        if matches!(hint, "Türkçe Dublaj" | "Türkçe Altyazı") {
            let label = format!("{} {hint}", track.label);
            if media::label(&label).is_some() {
                track.label = label;
            }
            track.edition = Some(hint.to_owned());
            track.language = audio(hint).map(str::to_owned);
        }
        if track.language.is_none() && track.edition.is_none() {
            track.language = audio(hint).map(str::to_owned);
        }
        if let Some(earlier) = self
            .0
            .iter_mut()
            .find(|t| t.deferred_key == track.deferred_key)
        {
            earlier.expires_at = earlier.expires_at.into_iter().chain(expires).min();
            if earlier.language != track.language {
                earlier.language = None;
            }
            if earlier.edition != track.edition {
                earlier.edition = None;
                if let Some(server) = earlier.server.as_deref() {
                    earlier.label = server.to_owned();
                }
            }
            return;
        }
        if self.0.len() >= 16 || self.0.iter().any(|t| t.key == track.key) {
            return;
        }
        let base = track.label.clone();
        let mut i = 1;
        while self.0.iter().any(|t| t.label == track.label) {
            i += 1;
            track.label = format!("{base} {i}");
            if media::label(&track.label).is_none() {
                return;
            }
        }
        self.0.push(track);
    }

    pub fn into_tracks(self) -> Vec<Track> {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_player_kinds_and_separate_public_keys() {
        let mut set = Players::default();
        let video = "https://sendvid.com/embed/River033";
        set.push(video, "", Edition::movie(), None);
        set.push(
            "https://sendvid.com/path/movie.mp4",
            "",
            Edition::series(),
            None,
        );
        set.push(
            "https://csst.online/embed/River033",
            "",
            Edition::series(),
            None,
        );
        assert!(set.0.is_empty());
        for (name, end) in [("River033", 12), ("River033", 20), ("River034", 19)] {
            set.push(
                &format!("https://sendvid.com/embed/{name}"),
                "Türkçe Dublaj 720p",
                Edition::series(),
                Some(end),
            );
        }
        let result = set.into_tracks();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].expires_at, Some(12));
        assert_eq!(result[1].language.as_deref(), Some("tr"));
        assert_ne!(result[0].label, result[1].label);
        assert!(
            result
                .iter()
                .all(|v| v.url.is_none() && !v.cast && !v.download)
        );
    }
}
