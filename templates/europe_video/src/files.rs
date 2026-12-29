// SPDX-License-Identifier: GPL-3.0-or-later
//! File selection within one already authorized on-demand programme.
use crate::{Alternatives, Fail, Result, clear, https, identifier};
use omnira_source_sdk::{content::Track, templates::playback::Links};
use std::collections::BTreeMap;

/// Preserve input order and the original key of a lone file. If the
/// broadcaster publishes several files under a quality key, choose the
/// primary deterministically and identify the others before SDK insertion.
#[derive(Default)]
pub struct BroadcastFiles {
    rows: Vec<(Track, u64)>,
    video: bool,
}

fn discriminator(url: &str, file_id: Option<&str>) -> u64 {
    // A short, reproducible local key, never an authorization or identity
    // check. Keep signatures and query parameters out of keys and labels.
    let path = url.split('?').next().unwrap_or_default();
    let host = path.trim_start_matches("https://").split('/').next().unwrap_or_default();
    let file = file_id.filter(|id| identifier(id)).unwrap_or(path);
    host.bytes().chain([0]).chain(file.bytes()).fold(0xcbf29ce484222325, |value, b| {
        (value ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

impl BroadcastFiles {
    /// Call only after rejecting protected, unrelated and non-media rows.
    /// Supply a public file ID when available, never a player session ID.
    pub fn offer(&mut self, mut track: Track, file_id: Option<&str>) -> bool {
        // Some event feeds publish captions before the first recording.
        // Never exhaust the last slot with text and lose the entire video.
        if self.rows.len() == 64
            || (self.rows.len() == 63 && !self.video && track.kind != "video")
            || clear::normalize(&mut track).is_err()
        {
            return false;
        }
        let Some(url) = track.url.as_deref().and_then(https) else {
            return false;
        };
        let id = discriminator(url, file_id);
        if self.rows.iter().any(|(old, other)| {
            old.url == track.url || (old.key == track.key && id == *other)
        }) {
            return false;
        }
        self.video |= track.kind == "video";
        self.rows.push((track, id));
        true
    }

    pub fn has_video(&self) -> bool {
        self.video
    }

    pub fn publish(self, links: &mut Links) -> Result<()> {
        let mut primary = BTreeMap::<String, u64>::new();
        for (track, id) in &self.rows {
            let first = primary.entry(track.key.clone()).or_insert(*id);
            *first = (*first).min(*id);
        }
        let mut files = Alternatives::default();
        for (mut track, id) in self.rows {
            let alternate = primary.get(&track.key) != Some(&id);
            let suffix = alternate.then(|| format!("file-{id:016x}"));
            if alternate {
                let label = format!("{} · #{:06x}", track.label, id & 0xffffff);
                if label.len() <= 256 {
                    track.label = label;
                }
            }
            if !files.offer(track, suffix.as_deref(), |url| https(url).is_some())? {
                return Err(Fail::Stale);
            }
        }
        files.publish(links)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video;
    use omnira_source_sdk::templates::media::{Edition, subtitle};

    #[test]
    fn tied_keys_follow_files_across_reorders_and_query_refresh() {
        let collect = |paths: [&str; 2]| {
            let mut files = BroadcastFiles::default();
            for path in paths {
                let url = format!("https://cdn.test/{path}");
                files.offer(video("hd", "HD", &url, "mp4").unwrap(), None);
            }
            let mut links = Links::default();
            files.publish(&mut links).unwrap();
            links.segment(Edition::movie(), "clear").unwrap().tracks
        };
        let first = collect(["a.mp4?v=1", "b.mp4"]);
        let next = collect(["b.mp4", "a.mp4?v=2"]);
        assert_ne!(first[0].key, first[1].key);
        assert_eq!(first[0].key, next[1].key);
        assert_eq!(first[1].key, next[0].key);
        assert!(first.iter().any(|t| t.key == "hd"));
    }

    #[test]
    fn caption_first_events_reserve_one_video_slot() {
        let mut files = BroadcastFiles::default();
        for n in 0..65 {
            files.offer(subtitle("de", "de", "vtt", format!("https://cdn.test/{n}.vtt")), None);
        }
        assert!(files.offer(video("main", "HD", "https://cdn.test/show.mp4", "mp4").unwrap(), None));
        let mut links = Links::default();
        files.publish(&mut links).unwrap();
        let tracks = links.segment(Edition::movie(), "full").unwrap().tracks;
        assert_eq!(tracks.len(), 64);
        assert_eq!(tracks[63].key, "main");
    }

    #[test]
    fn a_caption_cannot_stand_in_for_a_video() {
        let mut files = BroadcastFiles::default();
        files.offer(subtitle("cc", "de", "vtt", "https://cdn.test/de.vtt".into()), None);
        assert!(!files.has_video());
        assert!(matches!(files.publish(&mut Links::default()), Err(Fail::Unavailable)));
    }
}
