// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep published file identities distinct before Links de-duplicates by
//! key. No network, authentication, playlist expansion or automatic retry.
use omnira_source_sdk::{capabilities::Failure, content::Track, templates::playback::Links};
use std::collections::BTreeMap;

/// One selected programme and edition. Submit alternate callbacks only
/// after the guest's own identity, availability and rights checks.
/// A provider denial must be propagated before collecting any tracks.
#[derive(Default)]
pub struct Alternatives {
    keys: BTreeMap<String, usize>,
    rows: Vec<Track>,
    inspected: usize,
}

fn token(value: &str) -> bool {
    !matches!(value, "" | "." | "..")
        && value.len() <= 96
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

impl Alternatives {
    /// A primary keeps its historical key. Give each independent alternate
    /// a stable provider file ID or edition code. Never use a row ordinal,
    /// temporary URL, query, credential or the language alone as a file ID.
    /// False means an exact duplicate or an unusable optional candidate.
    pub fn offer(
        &mut self,
        mut track: Track,
        variant: Option<&str>,
        acceptable: impl FnOnce(&str) -> bool,
    ) -> Result<bool, Failure> {
        self.inspected += 1;
        if self.inspected > 512 {
            return Err(Failure::InvalidResponse);
        }
        if track.cast || track.download || track.deferred_key.is_some() {
            return Err(Failure::Permission);
        }
        if let Some(id) = variant {
            if !token(id) || track.key.len() + 1 + id.len() > 256 {
                return Err(Failure::InvalidResponse);
            }
            track.key.push('.');
            track.key.push_str(id);
        }
        if super::normalize(&mut track).is_err() || !track.url.as_deref().is_some_and(acceptable) {
            return Ok(false);
        }
        if let Some(&position) = self.keys.get(&track.key) {
            let old = &self.rows[position];
            if old.url == track.url
                && old.kind == track.kind
                && old.format == track.format
                && old.language == track.language
                && old.edition == track.edition
                && old.expires_at == track.expires_at
                && old.label == track.label
            {
                return Ok(false);
            }
            // Do not replace the user's original choice with another file
            // after a reordering or a stale provider response.
            return Err(Failure::Stale);
        }
        if self.rows.len() == super::LIMIT {
            return Err(Failure::InvalidResponse);
        }
        self.keys.insert(track.key.clone(), self.rows.len());
        self.rows.push(track);
        Ok(true)
    }

    pub fn has_video(&self) -> bool {
        self.rows.iter().any(|track| track.kind == "video")
    }

    /// Lazily try a separately published same-programme fallback if no
    /// playable video survived. Captions alone must not prevent fallback.
    /// Do not use this to retry after a failed authorization or exchange.
    pub fn fallback(
        &mut self,
        load: impl FnOnce(&mut Self) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        if !self.has_video() {
            load(self)?;
        }
        Ok(())
    }

    pub(super) fn into_tracks(self) -> Vec<Track> {
        self.rows
    }

    /// Finish one collector. A subtitle can never make a programme playable.
    pub fn publish(self, links: &mut Links) -> Result<(), Failure> {
        if !self.has_video() {
            return Err(Failure::Unavailable);
        }
        for track in self.rows {
            if !links.add(track)? {
                return Err(Failure::Stale);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::{Edition, subtitle};

    fn eligible(url: &str) -> bool {
        url.starts_with("https://media.example/")
    }

    fn movie(id: &str) -> Track {
        let mut item = Track::file(
            "hd",
            "video",
            "HD",
            format!("https://media.example/{id}.mp4"),
        );
        item.format = Some("mp4".into());
        item
    }

    #[test]
    fn preserve_equal_quality_public_alternatives_and_distinct_caption_ids() {
        let mut set = Alternatives::default();
        let caption = subtitle("en", "en", "vtt", "https://media.example/main.vtt".into());
        assert_eq!(set.offer(caption.clone(), None, eligible), Ok(true));
        assert_eq!(set.offer(caption, None, eligible), Ok(false));
        set.offer(
            subtitle("en", "en", "vtt", "https://media.example/cc.vtt".into()),
            Some("cc"),
            eligible,
        )
        .unwrap();
        set.offer(movie("original"), None, eligible).unwrap();
        set.offer(movie("alternate"), Some("other"), eligible)
            .unwrap();
        set.fallback(|_| panic!("valid primary must suppress the optional lookup"))
            .unwrap();
        let mut links = Links::default();
        set.publish(&mut links).unwrap();
        let tracks = links.segment(Edition::movie(), "main").unwrap().tracks;
        assert_eq!(
            tracks
                .iter()
                .map(|row| row.key.as_str())
                .collect::<Vec<_>>(),
            ["en", "en.cc", "hd", "hd.other"]
        );
    }

    #[test]
    fn bad_optional_file_does_not_consume_the_primary_key() {
        let mut set = Alternatives::default();
        let mut bad = movie("bad");
        bad.url = None;
        assert!(!set.offer(bad, None, eligible).unwrap());
        set.fallback(|set| {
            set.offer(movie("fallback"), None, eligible)?;
            Ok(())
        })
        .unwrap();
        assert!(set.has_video());
        assert_eq!(
            set.offer(movie("conflict"), None, eligible),
            Err(Failure::Stale)
        );
        assert_eq!(
            Alternatives::default().fallback(|_| Err(Failure::Permission)),
            Err(Failure::Permission)
        );
    }
}
