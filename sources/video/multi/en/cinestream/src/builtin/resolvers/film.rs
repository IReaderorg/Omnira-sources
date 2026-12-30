// SPDX-License-Identifier: GPL-3.0-or-later
//! ProjectFreeTV/PrimeSrc call loadExtractor on a returned URL in CSX.
//! Here a selected server may propose independently reviewed public
//! players. No returned URL is ever fetched by CineStream.
use super::{mediafire, primesrc, projectfreetv, regional, registered};
use omnira_regional_video::{media, routing};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    host::settings,
    templates::{media::Edition, playback::Links},
};
use serde_json::Value;
use std::hash::{DefaultHasher, Hasher};

/// Apply the same access restrictions to listings, selectors and returned
/// assets before deciding whether to offer a player or a direct rendition.
pub(in crate::builtin) fn public(row: &Value) -> bool {
    row.is_object()
        && crate::renditions::direct(row)
        && row.get("success").is_none_or(|ok| ok == true)
        && row["behaviorHints"]
            .get("notWebReady")
            .is_none_or(|v| v == false)
        && [
            "error",
            "locked",
            "premium",
            "requiresLogin",
            "vipLocked",
            "token",
            "authorization",
            "embed",
            "external",
            "auth",
            "referrer",
            "cookie",
            "password",
            "challenge",
            "protected",
        ]
        .iter()
        .all(|key| row[*key].is_null() || row[*key] == false)
}

/// Match the registered player before treating the path as media. An
/// unsupported edition or malformed asset on this host is not a file.
pub(in crate::builtin) fn player_origin(url: &str) -> bool {
    let relay = omnira_regional_video::players::MODIPLAY;
    registered::public_player_origin(url)
        || url
            .strip_prefix(relay.origin)
            .is_some_and(|p| p.starts_with('/'))
}

pub(super) fn player(url: &str, kind: &str) -> Option<Track> {
    use omnira_regional_video::players;
    if url.len() > 512 || url.contains(['?', '#', '%', '\\']) || super::anizone::preview(url) {
        return None;
    }
    let edition = match kind {
        "movie" => Edition::movie(),
        "series" => Edition::series(),
        "anime" => Edition::anime(),
        _ => return None,
    };
    // This relay is explicitly registered in CineStream.kt, not part
    // of the global player table. Forward only its exact public slug.
    let relay = players::MODIPLAY;
    if let Some(asset) = relay.asset(url) {
        if relay.page(&asset).ok()? != url {
            return None;
        }
        return relay.proposed(url).ok();
    }
    registered::public_player_for(url, edition)
}

/// CSX CineStreamUtils.kt loadSourceNameExtractor reserves these families.
/// A match here alone never authorizes a service or a direct file.
pub(in crate::builtin) fn named_page(url: &str) -> bool {
    let Some((host, _)) = url.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
        return false;
    };
    host.split('.').any(|part| {
        matches!(
            part,
            "hubcloud"
                | "vcloud"
                | "gdflix"
                | "gdlink"
                | "fastdlserver"
                | "linksmod"
                | "hubdrive"
                | "gofile"
                | "driveleech"
                | "driveseed"
                | "howblogs"
        )
    })
}

pub(super) fn named_file(url: &str) -> Option<Track> {
    if url.len() > 512 || url.contains(['?', '#', '%', '\\']) || super::anizone::preview(url) {
        return None;
    }
    crate::csx_file_players::proposed(url)
}

fn proposal(url: &str) -> Option<Track> {
    use registered::Service;
    if url.len() > 512
        || url.contains(['?', '#', '%', '\\'])
        || !url.starts_with("https://")
        || super::anizone::preview(url)
    {
        return None;
    }
    if let Some(asset) = mediafire::asset(url) {
        let page = mediafire::selected(&asset).ok()?;
        if page.page != url
            || page.id.is_empty()
            || page.name.is_some_and(|n| !mediafire::permitted_name(n))
        {
            return None;
        }
        let mut track = Track::extracted(
            "mediafire",
            "video",
            mediafire::LABEL,
            mediafire::SERVICE,
            &asset,
        )
        .ok()?;
        track.server = Some(mediafire::LABEL.into());
        track.seekable = true;
        return Some(track);
    }
    if let Some(track) = registered::km_file(url) {
        return Some(track);
    }
    let site = registered::km_route(url).or_else(|| {
        [Service::Vidoza, Service::Videzz, Service::FourShared]
            .into_iter()
            .find(|svc| svc.code(url).is_some())
    })?;
    let track = site.proposed(url).ok()?;
    let key = track.deferred_key.as_deref()?.rsplit('/').next()?;
    // This dispatcher accepts the exact published embed, not a conversion
    // between a file listing, a download, a share or a different hostname.
    (site.page(key).ok()? == url).then_some(track)
}

/// The host owns expiry decisions. A selected reply must never extend the
/// listing's deadline or drop a malformed explicit restriction.
pub(crate) fn deadline(rows: &[&Value]) -> Result<Option<u64>, Failure> {
    let mut until = None;
    for row in rows {
        for key in ["expiresAt", "expires_at"] {
            if row[key].is_null() {
                continue;
            }
            let value = row[key]
                .as_u64()
                .filter(|s| (1..=253_402_300_799).contains(s))
                .ok_or(Failure::InvalidResponse)?;
            until = Some(until.map_or(value, |old: u64| old.min(value)));
        }
    }
    Ok(until)
}

#[derive(Default)]
pub(super) struct Choices {
    pub(super) direct: bool,
    pub(super) tracks: Vec<Track>,
}

impl Choices {
    /// CSX loadSourceNameExtractor handles named file pages before global
    /// players. A recognized but invalid page must not become direct video.
    pub(super) fn dispatch(&mut self, url: &str, kind: &str, rows: &[&Value]) -> bool {
        if player_origin(url) {
            if let Some(track) = player(url, kind) {
                self.offer(track, rows);
            }
            return true;
        }
        if named_page(url) {
            if let Some(track) = named_file(url) {
                self.offer(track, rows);
            }
            return true;
        }
        self.consider(url, rows);
        false
    }

    pub(super) fn collect_files(
        self,
        streams: &[Value],
        links: &mut Links,
    ) -> Result<Self, Failure> {
        // The final media validator may reject every apparent direct file.
        // Only an empty result can fall back to independent players.
        let direct = match super::collect(streams, &[], links) {
            Ok(()) => true,
            Err(Failure::Unavailable) => false,
            Err(error) => return Err(error),
        };
        self.finish(direct)
    }

    pub(super) fn consider(&mut self, url: &str, rows: &[&Value]) {
        let Some(track) = proposal(url) else { return };
        self.offer(track, rows);
    }

    pub(super) fn offer(&mut self, mut track: Track, rows: &[&Value]) {
        let Ok(until) = deadline(rows) else { return };
        let Some(handle) = track.deferred_key.as_deref() else {
            return;
        };
        if track.url.is_some() || track.kind != "video" || track.cast || track.download {
            return;
        }
        if let Some(old) = self
            .tracks
            .iter_mut()
            .find(|t| t.deferred_key == track.deferred_key)
        {
            old.expires_at = old.expires_at.into_iter().chain(until).min();
            return;
        }
        if self.tracks.len() >= 16 {
            return;
        }
        // Key by the reviewed service AND opaque asset, independently of
        // reply order, mutable quality labels and rotating expiry.
        let mut identity = DefaultHasher::new();
        identity.write(handle.as_bytes());
        track.key = format!("resolver-{:016x}", identity.finish());
        track.expires_at = until;
        if let Some(n) = rows
            .iter()
            .find_map(|r| r["quality"].as_str().and_then(media::quality))
        {
            track.label.push_str(&format!(" {n}p"));
        }
        if let Some(lang) = rows
            .iter()
            .find_map(|row| {
                row["lang"]
                    .as_str()
                    .or_else(|| row["language"].as_str())
                    .and_then(media::language)
            })
            .filter(|s| (2..=3).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic()))
        {
            track.language = Some(lang.to_ascii_lowercase());
            track
                .label
                .push_str(&format!(" {}", lang.to_ascii_uppercase()));
        }
        if let Some(edition) = rows
            .iter()
            .find_map(|r| r["edition"].as_str())
            .filter(|e| matches!(*e, "Dual audio" | "Multi audio" | "Dubbed"))
        {
            track.edition = Some(edition.to_owned());
            track.label.push(' ');
            track.label.push_str(edition);
        }
        self.tracks.push(track);
    }

    pub(super) fn finish(mut self, direct: bool) -> Result<Self, Failure> {
        if !direct && self.tracks.is_empty() {
            return Err(Failure::Unavailable);
        }
        self.direct = direct;
        self.tracks
            .sort_by(|a, b| a.label.cmp(&b.label).then(a.key.cmp(&b.key)));
        // Opaque handles stay out of UI labels even on identical mirrors.
        let mut from = 0;
        while from < self.tracks.len() {
            let count = self.tracks[from..]
                .iter()
                .take_while(|t| t.label == self.tracks[from].label)
                .count();
            if count > 1 {
                for (i, track) in self.tracks[from..from + count].iter_mut().enumerate() {
                    track.label.push_str(&format!(" {}", i + 1));
                }
            }
            from += count;
        }
        Ok(self)
    }
}

pub(super) fn direct(selected: Choices) -> Result<(), Failure> {
    if selected.direct {
        Ok(())
    } else {
        Err(Failure::Unavailable)
    }
}

/// Called after the standard registry has validated steps and the handle.
/// The normal direct route remains available on hosts without routing v1.
pub(crate) fn selected(
    request: &Request,
    provider: &str,
    kind: &str,
    id: &str,
    edition: Edition<'_>,
) -> Result<Page, Failure> {
    if request.cursor.is_some() {
        return Err(Failure::Stale);
    }
    if settings::get("playback.provider").as_deref() != Some(provider)
        || !request.playback_links()?.is_some_and(|h| {
            h.strip_prefix("builtin.")
                .and_then(|v| v.split_once('.'))
                .is_some_and(|(k, _)| k == provider)
        })
    {
        return Err(Failure::Permission);
    }
    let mut links = Links::default();
    let picks = match provider {
        projectfreetv::KEY => projectfreetv::routed(kind, id, &mut links),
        primesrc::KEY => primesrc::routed(kind, id, &mut links),
        key if regional::SITES.iter().any(|s| s.key == key) => {
            regional::routed(key, kind, id, &mut links)
        }
        _ => return Err(Failure::Unsupported),
    }?;
    let mut tracks = if picks.direct {
        links.segment(edition, "renditions")?.tracks
    } else {
        Vec::new()
    };
    tracks.extend(picks.tracks);
    routing::selected(request, edition, "CineStream", tracks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_keep_the_first_deadline_and_distinct_players_keep_their_identities() {
        let mut options = Choices::default();
        for expiry in [2_100_000_000_u64, 2_000_000_000, 2_200_000_000] {
            options.consider(
                "https://vidoza.net/embed-UnitCase1.html",
                &[&serde_json::json!({"expiresAt":expiry,"lang":"it","quality":"720p"})],
            );
        }
        let track = &options.tracks[0];
        assert_eq!(
            track.deferred_key.as_deref(),
            Some("extract/org.omnira.en.vidozapublic/public1.UnitCase1")
        );
        assert_eq!(track.expires_at, Some(2_000_000_000));
        assert_eq!(track.language.as_deref(), Some("it"));
        assert!(track.label.ends_with("720p IT"));
        assert!(track.url.is_none() && !track.download && !track.cast);
        let key = track.key.clone();
        options.consider("https://videzz.net/embed-UnitCase1.html", &[]);
        let picks = options.finish(false).unwrap();
        assert_eq!(picks.tracks.len(), 2);
        assert_ne!(picks.tracks[0].key, picks.tracks[1].key);
        let mut reordered = Choices::default();
        reordered.consider("https://videzz.net/embed-UnitCase1.html", &[]);
        reordered.consider("https://vidoza.net/embed-UnitCase1.html", &[]);
        assert_eq!(reordered.tracks[1].key, key);
        assert!(direct(picks).is_err());
    }

    #[test]
    fn repeated_site_labels_remain_distinct_and_bounded_without_disclosing_asset_keys() {
        let mut options = Choices::default();
        options.consider(
            "https://vidoza.net/embed-NoExpiry.html",
            &[&serde_json::json!({"expiresAt":"bad"})],
        );
        assert!(options.tracks.is_empty());
        for index in 10..40 {
            options.consider(
                &format!("https://vidoza.net/embed-UnitCase{index}.html"),
                &[],
            );
        }
        let picks = options.finish(true).unwrap();
        assert_eq!(picks.tracks.len(), 16);
        let mut labels = std::collections::BTreeSet::new();
        for track in &picks.tracks {
            assert!(labels.insert(&track.label));
            assert!(!track.label.contains("UnitCase"));
        }
        assert!(direct(picks).is_ok());
    }

    #[test]
    fn rejects_foreign_queries_private_files_and_rewritten_player_addresses() {
        for url in [
            "https://send.now.invalid/Unit01",
            "https://vikingfile.com/f/Unit01?ref=123",
            "http://one.kmcloud.lol/s/Unit01",
            "https://www.mediafire.com/file/Unit01/trailer.mp4/file",
            "https://www.4shared.com/file/Unit01",
            "https://player.example.org/embed-UnitCase1.html",
        ] {
            assert!(proposal(url).is_none());
        }
    }
}
