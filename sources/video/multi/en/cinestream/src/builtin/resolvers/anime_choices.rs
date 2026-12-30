// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX 13903aa1: the extractor callbacks of a single selected anime episode.
//! A proposed extractor receives only its own public file identity, after review.
use super::{anime_direct, anime_steps, anineko, mapped_anime, mediafire, registered as services};
use crate::renditions;
use omnira_regional_video::routing::{CHOICES, ROUTING};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Segment, Track},
    host::settings,
    templates::{media::Edition, playback::Links},
};
use serde_json::Value;

const MAX_CHOICES: usize = 16;
const MAX_TRACKS: usize = 64;

pub(crate) fn handles(provider: &str) -> bool {
    matches!(
        provider,
        "reanime" | "animetoshohttp" | "anineko" | "anikoto"
    ) && ROUTING.supported()
}

#[derive(Default)]
pub(super) struct Servers(Vec<Track>);

fn public_file(url: &str, episode: u32) -> Option<Track> {
    use services::Service;
    let origin = renditions::candidate(url)?;
    let file = url.rsplit('/').next()?;
    if super::anizone::preview(file) || !anime_direct::same_episode(file, Some(episode)) {
        return None;
    }
    if origin == mediafire::BASE {
        let key = mediafire::asset(url)?;
        let item = mediafire::selected(&key).ok()?;
        if item.page != url
            || item
                .name
                .is_some_and(|n| !anime_direct::same_episode(n, Some(episode)))
        {
            return None;
        }
        let mut track = Track::extracted(
            &format!("mediafire-{}", item.id),
            "video",
            mediafire::LABEL,
            mediafire::SERVICE,
            &key,
        )
        .ok()?;
        track.server = Some(mediafire::LABEL.into());
        track.seekable = true;
        return Some(track);
    }
    let service = services::km_route(url).or_else(|| {
        [Service::FourShared, Service::Vidoza, Service::Videzz]
            .into_iter()
            .find(|site| site.origin() == origin)
    })?;
    let track = service.proposed(url).ok()?;
    // Do not translate a share or download link into a different embed.
    let opaque = track.deferred_key.as_deref()?.rsplit('/').next()?;
    (service.page(opaque).ok()? == url).then_some(track)
}

impl Servers {
    pub(super) fn offer(
        &mut self,
        url: &str,
        episode: u32,
        name: Option<&str>,
        edition: Option<&str>,
        expiry: Option<&Value>,
    ) -> bool {
        let Some(mut track) = public_file(url, episode) else {
            use services::Service;
            let Some(origin) = renditions::candidate(url) else {
                return false;
            };
            // A malformed or protected player page ending in .mp4 still is
            // not a file. Never send it into the direct-media branch.
            return origin == mediafire::BASE
                || [
                    Service::SendNow,
                    Service::VikingFile,
                    Service::KmCloud,
                    Service::Vidoza,
                    Service::Videzz,
                    Service::FourShared,
                ]
                .iter()
                .any(|site| origin == site.origin());
        };
        // An invalid expiry must not turn a player into unrestricted direct media.
        track.expires_at = match expiry {
            None | Some(Value::Null) => None,
            Some(v) => match v.as_u64().filter(|n| (1..=253_402_300_799).contains(n)) {
                Some(n) => Some(n),
                None => return true,
            },
        };
        if let Some(name) = name.filter(|s| !s.eq_ignore_ascii_case(&track.label)) {
            track.label = format!("{name} / {}", track.label);
        }
        track.edition = edition.map(str::to_owned);
        track.key = format!("{}.{}", edition.unwrap_or("original"), track.key);
        if let Some(first) = self.0.iter_mut().find(|other| other.key == track.key) {
            first.expires_at = first.expires_at.into_iter().chain(track.expires_at).min();
        } else if self.0.len() < MAX_CHOICES {
            self.0.push(track);
        }
        true
    }

    pub(super) fn segments(
        mut self,
        direct: Result<Segment, Failure>,
        choices: bool,
        editions: bool,
    ) -> Result<Vec<Segment>, Failure> {
        let edition = Edition::anime();
        match direct {
            Ok(mut segment) => {
                let count = segment.tracks.len();
                if count > MAX_TRACKS {
                    return Err(Failure::InvalidResponse);
                }
                self.0.truncate(MAX_TRACKS - count);
                if choices && !self.0.is_empty() {
                    if segment.tracks.iter().any(|t| t.kind == "subtitle") {
                        // A direct button's captions must never be attributed
                        // to a separately hosted version of this episode.
                        if editions {
                            return Ok(vec![segment, edition.segment("mirrors", self.0)]);
                        }
                    } else {
                        segment.tracks.extend(self.0);
                    }
                }
                Ok(vec![segment])
            }
            Err(Failure::Unavailable) if self.0.len() == 1 => {
                Ok(vec![edition.segment("handoff", self.0)])
            }
            Err(Failure::Unavailable) if choices && !self.0.is_empty() => {
                Ok(vec![edition.segment("renditions", self.0)])
            }
            Err(reason) => Err(reason),
        }
    }
}

pub(crate) fn resolve(request: &Request, provider: &str) -> Result<Page, Failure> {
    if !handles(provider) || settings::get("playback.provider").as_deref() != Some(provider) {
        return Err(Failure::Permission);
    }
    let (approved, target) = request
        .playback_links()?
        .and_then(|h| h.strip_prefix("builtin."))
        .and_then(|tail| tail.split_once('.'))
        .filter(|(key, _)| *key == provider)
        .ok_or(Failure::Permission)?;
    let id = super::target(approved, target)?
        .strip_prefix("anime.")
        .ok_or(Failure::Permission)?
        .replace('.', ":");
    // This is a selected provider, not a terminal extractor. The latter's
    // direct-only response helper intentionally rejects all deferred keys.
    let (key, cursor) = request.extraction()?;
    if cursor.is_some() {
        return Err(Failure::Stale);
    }
    let mut servers = Servers::default();
    let mut links = Links::default();
    let title = || settings::get("playback.title").ok_or(Failure::Permission);
    let result = match provider {
        "reanime" | "animetoshohttp" => {
            mapped_anime::selected(provider, &id, &mut links, &mut servers)
        }
        "anineko" => anineko::selected(&title()?, &id, &mut links, &mut servers),
        "anikoto" => anime_steps::selected(provider, &id, &title()?, &mut links, &mut servers),
        _ => return Err(Failure::Unsupported),
    };
    let edition = Edition::anime();
    let direct = result.and_then(|()| links.segment(edition, "renditions"));
    let groups = servers.segments(
        direct,
        CHOICES.supported(),
        target.starts_with("steps.") && crate::EDITIONS.supported(),
    )?;
    let part = edition.part("selection", "CineStream", groups);
    Ok(edition.work(key, "CineStream", vec![part]).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> Servers {
        let mut set = Servers::default();
        for url in [
            "https://vidoza.net/embed-River001.html",
            "https://send.now/Quiet09",
        ] {
            assert!(set.offer(url, 2, None, Some("sub"), Some(&Value::from(3000))));
        }
        set
    }

    fn clear(caption: bool) -> Result<Segment, Failure> {
        let mut links = Links::default();
        links.add(Track::file(
            "film",
            "video",
            "HD",
            "https://cdn.example.org/e2.mp4".into(),
        ))?;
        if caption {
            links.add(Track::file(
                "cue",
                "subtitle",
                "EN",
                "https://cc.example.org/e2.vtt".into(),
            ))?;
        }
        links.segment(Edition::anime(), "renditions")
    }

    #[test]
    fn mixed_selection_preserves_direct_files_and_never_unions_unrelated_cues() {
        let mixed = pair().segments(clear(false), true, false).unwrap();
        let [file, first, second] = mixed[0].tracks.as_slice() else {
            panic!()
        };
        assert_eq!(file.key, "film");
        assert_eq!(
            first.deferred_key.as_deref(),
            Some("extract/org.omnira.en.vidozapublic/public1.River001")
        );
        assert_eq!(
            second.deferred_key.as_deref(),
            Some("extract/org.omnira.en.sendnowpublic/public1.Quiet09")
        );
        assert_ne!(first.key, second.key);
        for pending in [first, second] {
            assert_eq!(pending.expires_at, Some(3000));
            assert_eq!(pending.edition.as_deref(), Some("sub"));
            assert!(pending.url.is_none() && !pending.download && !pending.cast);
        }
        let grouped = pair().segments(clear(true), true, true).unwrap();
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].tracks[1].kind, "subtitle");
        assert!(grouped[1].tracks.iter().all(|t| t.deferred_key.is_some()));
        assert_eq!(
            pair().segments(clear(true), true, false).unwrap()[0]
                .tracks
                .len(),
            2
        );
        assert_eq!(
            pair().segments(clear(false), false, true).unwrap()[0]
                .tracks
                .len(),
            1
        );
    }

    #[test]
    fn absent_approval_and_failed_requests_do_not_become_mirrors() {
        assert!(matches!(
            pair().segments(Err(Failure::Permission), true, true),
            Err(Failure::Permission)
        ));
        assert!(matches!(
            pair().segments(Err(Failure::Stale), true, true),
            Err(Failure::Stale)
        ));
        assert!(
            pair()
                .segments(Err(Failure::Unavailable), false, true)
                .is_err()
        );
        let mut servers = Servers::default();
        for raw in [
            "https://send.now/Quiet09?redirect=other",
            "https://send.now.evil.example/Quiet09",
            "https://www.4shared.com/file/Quiet09",
            "https://www.mediafire.com/file/Quiet09/ep3.mp4/file",
            "https://vidoza.net/embed-River001.html#part",
        ] {
            servers.offer(raw, 2, None, None, None);
        }
        let url = "https://www.mediafire.com/file/Quiet09/ep2.mp4/file";
        assert!(servers.offer(url, 2, None, None, Some(&Value::from(0))));
        assert!(servers.0.is_empty());
        for expires in [900, 400, 700] {
            assert!(servers.offer(url, 2, None, None, Some(&Value::from(expires))));
        }
        let group = servers
            .segments(Err(Failure::Unavailable), false, false)
            .unwrap();
        assert_eq!(group[0].key, "handoff");
        assert_eq!(group[0].tracks.len(), 1);
        assert_eq!(group[0].tracks[0].expires_at, Some(400));
    }

    #[test]
    fn mirrors_do_not_displace_direct_tracks() {
        let mut offers = Servers::default();
        for index in 0..20 {
            offers.offer(
                &format!("https://send.now/River{index}"),
                2,
                None,
                None,
                None,
            );
        }
        assert_eq!(offers.0.len(), 16);
        let mut links = Links::default();
        for index in 0..63 {
            links
                .add(Track::file(
                    &format!("video{index}"),
                    "video",
                    "HD",
                    format!("https://cdn.example.org/{index}.mp4"),
                ))
                .unwrap();
        }
        let group = offers
            .segments(links.segment(Edition::anime(), "renditions"), true, false)
            .unwrap();
        assert_eq!(group[0].tracks.len(), 64);
        assert_eq!(group[0].tracks[62].key, "video62");
        assert_eq!(group[0].tracks[63].label, "SendNow");
    }
}
