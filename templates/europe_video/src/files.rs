// SPDX-License-Identifier: GPL-3.0-or-later
//! File selection within one already authorized on-demand programme.
use crate::{Alternatives, Fail, Result, clear, https, identifier, publication};
use omnira_source_sdk::{content::Track, templates::playback::Links};
use std::collections::BTreeMap;

/// Preserve input order and the original key of a lone file. If the
/// broadcaster publishes several files under a quality key, choose the
/// primary deterministically and identify the others before SDK insertion.
#[derive(Default)]
pub struct BroadcastFiles {
    rows: Vec<(Track, u64)>,
    video: bool,
    deadline: Option<u64>,
}

impl BroadcastFiles {
    /// Bind all renditions and sidecars to the same publisher window.
    pub fn until(deadline: Option<u64>) -> Self {
        Self {
            deadline,
            ..Self::default()
        }
    }

    /// Call only after rejecting protected, unrelated and non-media rows.
    /// Supply a public file ID when available, never a player session ID.
    pub fn offer(&mut self, track: Track, file_id: Option<&str>) -> bool {
        self.offer_variant(track, file_id, None)
    }

    pub fn offer_variant(
        &mut self,
        mut track: Track,
        file_id: Option<&str>,
        role: Option<&str>,
    ) -> bool {
        // Some event feeds publish captions before the first recording.
        // Never exhaust the last slot with text and lose the entire video.
        if self.rows.len() == 64
            || (self.rows.len() == 63 && !self.video && track.kind != "video")
            || publication::restrict(&mut track, self.deadline).is_err()
            || clear::normalize(&mut track).is_err()
        {
            return false;
        }
        let Some(url) = track.url.as_deref().and_then(https) else {
            return false;
        };
        let Some((host, path)) = url.trim_start_matches("https://").split_once('/') else {
            return false;
        };
        // A public static filename can distinguish anonymous alternatives.
        // Never key on a signed URL, a query, or a temporary path prefix.
        let filename = path
            .split('?')
            .next()
            .and_then(|s| s.rsplit('/').next())
            .filter(|s| s.len() <= 96 && identifier(s) && crate::format_from_url(s).is_some());
        let file = file_id.filter(|s| identifier(s)).or(filename);
        let id = host
            .bytes()
            .fold(publication::variant(&track, file, role), |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
        if self
            .rows
            .iter()
            .any(|(old, other)| old.url == track.url || (old.key == track.key && id == *other))
        {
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
            files.offer(
                subtitle("de", "de", "vtt", format!("https://cdn.test/{n}.vtt")),
                None,
            );
        }
        assert!(files.offer(
            video("main", "HD", "https://cdn.test/show.mp4", "mp4").unwrap(),
            None
        ));
        let mut links = Links::default();
        files.publish(&mut links).unwrap();
        let tracks = links.segment(Edition::movie(), "full").unwrap().tracks;
        assert_eq!(tracks.len(), 64);
        assert_eq!(tracks[63].key, "main");
    }

    #[test]
    fn a_caption_cannot_stand_in_for_a_video() {
        let mut files = BroadcastFiles::default();
        files.offer(
            subtitle("cc", "de", "vtt", "https://cdn.test/de.vtt".into()),
            None,
        );
        assert!(!files.has_video());
        assert!(matches!(
            files.publish(&mut Links::default()),
            Err(Fail::Unavailable)
        ));
    }

    #[test]
    fn query_only_mirrors_need_public_evidence_and_share_the_strictest_window() {
        let mut files = BroadcastFiles::until(Some(900));
        for (i, codec) in ["h264", "h265", "h264"].into_iter().enumerate() {
            let mut row = video(
                "hd",
                "HD",
                &format!("https://cdn.test/file.mp4?v={i}"),
                "mp4",
            )
            .unwrap();
            row.codec = Some(codec.into());
            assert_eq!(files.offer(row, None), i != 2);
        }
        let mut sub = subtitle("cc", "fr", "vtt", "https://cdn.test/fr.vtt".into());
        sub.expires_at = Some(800);
        files.offer(sub, None);
        let mut links = Links::default();
        files.publish(&mut links).unwrap();
        let tracks = links.segment(Edition::movie(), "files").unwrap().tracks;
        assert_eq!(tracks.len(), 3);
        assert_ne!(tracks[0].key, tracks[1].key);
        assert_eq!(tracks[1].expires_at, Some(900));
        assert_eq!(tracks[2].expires_at, Some(800));
    }
}
