// SPDX-License-Identifier: GPL-3.0-or-later
//! The upstream dispatcher recognizes domain families. Here that only picks
//! the key format. Dispatch requires a separately installed extractor whose
//! reviewed origin is the exact scheme and hostname from this specific link.
use super::Profile;
use crate::mediafire;
use europe_video::https;
use omnira_source_sdk::content::Track;
use std::hash::{DefaultHasher, Hash, Hasher};

pub(super) fn key(prefix: &str, url: &str) -> String {
    // Track identities remain stable across a change of URL signature.
    let mut hash = DefaultHasher::new();
    url.split('?').next().unwrap_or_default().hash(&mut hash);
    format!("{prefix}-{:016x}", hash.finish())
}

pub(super) fn extractor(profile: Profile, url: &str) -> Option<Track> {
    if profile == Profile::Bolly
        && let Some(asset) = crate::file_button::fastdl_key(url)
    {
        return omnira_regional_video::routing::by_origin(
            &format!("file-{}", crate::file_pages::identity(url)),
            "FastDLServer",
            crate::file_button::FASTDL,
            &asset,
        )
        .ok();
    }
    let (host, path) = https(url)?.strip_prefix("https://")?.split_once('/')?;
    if path.contains(['?', '#', '%']) || !super::allowed(path) {
        return None;
    }
    let (label, asset) = if host == "www.mediafire.com" {
        (mediafire::LABEL, mediafire::asset(url)?)
    } else {
        file(profile, host, path)?
    };
    let handle = format!("extract/host/{host}/{asset}");
    if handle.len() > 256 {
        return None;
    }
    let mut track = Track::deferred(&key("file", url), "video", label, handle);
    track.server = Some(label.to_owned());
    track.seekable = true;
    Some(track)
}

fn file(profile: Profile, host: &str, path: &str) -> Option<(&'static str, String)> {
    let (name, suffix) = host.rsplit_once('.')?;
    if suffix.len() < 2
        || matches!(
            suffix,
            "local" | "localhost" | "test" | "invalid" | "internal" | "onion"
        )
    {
        return None;
    }
    let label = match (profile, name) {
        (Profile::Bolly, "fastdlserver") => "FastDLServer",
        (Profile::Drive, "hubcloud") => "HubCloud",
        (Profile::Mod, "driveseed") => "DriveSeed",
        (Profile::Mod, "driveleech") => "DriveLeech",
        (Profile::Vega, "vcloud" | "v-cloud") => "V-Cloud",
        (Profile::Bolly | Profile::Drive, "gdlink" | "gdflix") => "GDFlix",
        (Profile::Bolly | Profile::Drive, sub)
            if sub
                .strip_suffix(".gdflix")
                .and_then(|v| v.strip_prefix("new"))
                .is_some_and(|v| v.len() <= 3 && v.bytes().all(|b| b.is_ascii_digit())) =>
        {
            "GDFlix"
        }
        _ => return None,
    };
    let (prefix, id) = path.split_once('/')?;
    if !matches!(prefix, "file" | "video" | "drive" | "d")
        || !(3..=96).contains(&id.len())
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return None;
    }
    Some((label, format!("csx1.{prefix}.{id}")))
}

/// The six standalone providers all end their named file-host branches
/// with loadExtractor. Their listings are movie or series, never anime.
pub(super) fn player(url: &str, episode: bool) -> Option<Track> {
    use omnira_source_sdk::templates::media::Edition;
    if url.len() > 512 || url.contains(['?', '#', '%', '\\']) || !super::allowed(url) {
        return None;
    }
    let edition = if episode {
        Edition::series()
    } else {
        Edition::movie()
    };
    let mut track = crate::player_routes::public_player_for(url, edition)?;
    // Raw codec keys may contain periods. Targets uses a dot for the cut
    // prefix, so give the complete player URL one stable, opaque identity.
    track.key = key("player", url);
    Some(track)
}

/// Wildcard upstream families alone do not qualify for a refreshed
/// choice. Require the independent codec to round-trip the exact origin,
/// route and file identifier. MediaFire already uses its own exact codec.
pub(super) fn reviewed(url: &str, track: &Track) -> bool {
    if crate::file_button::fastdl_key(url).is_some() {
        return extractor(Profile::Bolly, url)
            .is_some_and(|known| known.deferred_key == track.deferred_key);
    }
    if url.starts_with("https://www.mediafire.com/") {
        return mediafire::asset(url).is_some_and(|asset| {
            track.deferred_key.as_deref()
                == Some(format!("extract/host/www.mediafire.com/{asset}").as_str())
        });
    }
    crate::file_pages::proposed(url).is_some_and(|offer| {
        offer.deferred_key.is_some() && offer.deferred_key == track.deferred_key
    })
}
