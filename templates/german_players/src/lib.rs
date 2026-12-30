// SPDX-License-Identifier: GPL-3.0-or-later
//! Merge German catalog rows from one selected part. All network activity
//! stays with the provider, the separately reviewed resolver or the player.
pub use film_controls::services::public_player_origin as is_player;
use film_controls::{PASSIVE, coordinate::excluded, services::public_player_for};
use omnira_cloud_video::renditions;
use omnira_regional_video::{media, routing, web};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    templates::{media::Edition, playback::Links},
};
use serde_json::Value;

pub fn expiry(row: &Value) -> Option<Option<u64>> {
    let mut until = None;
    for key in ["expiresAt", "expires_at"] {
        if !row[key].is_null() {
            let n = row[key]
                .as_u64()
                .filter(|v| (1..=253_402_300_799).contains(v))?;
            until = Some(until.map_or(n, |v: u64| v.min(n)));
        }
    }
    Some(until)
}

/// A malformed embed must not fall through to a direct player file,
/// even when it has a media extension or a declared MIME type.
pub fn supported(url: &str, edition: Edition<'_>, routing: bool) -> bool {
    !is_player(url) || routing && public_player_for(url, edition).is_some()
}

fn deadline(track: &mut Track, until: Option<u64>) {
    if let Some(limit) = until {
        track.expires_at = Some(track.expires_at.map_or(limit, |n| n.min(limit)));
    }
}

#[derive(Default)]
struct Selections {
    direct: Vec<Value>,
    pending: Vec<Track>,
}

impl Selections {
    fn push(&mut self, row: Value, edition: Edition<'_>) {
        let Some(url) = row["url"]
            .as_str()
            .filter(|s| renditions::candidate(s).is_some())
        else {
            return;
        };
        let Some(until) = expiry(&row) else { return };
        if !renditions::direct(&row) {
            return;
        }
        if !is_player(url) {
            let mut file = row;
            if let Some(end) = until {
                file["expiresAt"] = end.into();
            }
            self.direct.push(file);
            return;
        }
        let Some(mut item) = public_player_for(url, edition) else {
            return;
        };
        let lang = row["lang"]
            .as_str()
            .and_then(media::language)
            .map(str::to_owned);
        if let Some(known) = self
            .pending
            .iter_mut()
            .find(|t| t.deferred_key == item.deferred_key)
        {
            deadline(known, until);
            if known.language != lang {
                known.language = None;
            }
            return;
        }
        if self.pending.len() >= 16 || self.pending.iter().any(|t| t.key == item.key) {
            return;
        }
        deadline(&mut item, until);
        if let Some(s) = row["server"].as_str().and_then(media::label) {
            item.label = s.to_owned();
            item.server = Some(s.into());
        }
        if let Some(hint) = row["quality"].as_str() {
            media::describe_choice(&mut item, hint, "Multi Audio");
        }
        item.language = lang;
        let label = item.label.clone();
        let mut i = 1;
        while self.pending.iter().any(|prior| prior.label == item.label) {
            i += 1;
            let short: String = label.chars().take(40).collect();
            item.label = if short.len() <= 43 {
                format!("{short} {i}")
            } else {
                format!("Server {i}")
            };
        }
        self.pending.push(item);
    }
}

pub fn selected(
    request: &Request,
    edition: Edition<'_>,
    label: &str,
    rows: Vec<Value>,
    until: Option<u64>,
) -> Result<Page, Failure> {
    let mut offers = Selections::default();
    for row in rows.into_iter().take(128) {
        offers.push(row, edition);
    }
    let mut links = Links::default();
    let mut tracks = match renditions::proposals(&offers.direct, &[], &mut links) {
        Ok(()) => links.segment(edition, "renditions")?.tracks,
        Err(Failure::Unavailable) if !offers.pending.is_empty() => vec![],
        Err(e) => return Err(e),
    };
    tracks.extend(offers.pending);
    for track in &mut tracks {
        deadline(track, until);
    }
    routing::selected(request, edition, label, tracks)
}

/// A passive iframe is a reference to an installed player, never evidence
/// that an arbitrary src is a movie file. Keep the exact registered path.
pub fn frames(body: &str, selector: &str, edition: Edition<'_>) -> Result<Vec<Track>, Failure> {
    if !routing::ROUTING.supported() {
        return Err(Failure::Unsupported);
    }
    let mut offers = Selections::default();
    let selector = format!(
        "{selector}:not([srcdoc]):not(.ad):not([data-premium]):not([data-locked]){PASSIVE}"
    );
    for row in web::rows(
        body,
        &selector,
        &[("", "src"), ("", "title"), ("", "aria-label")],
        64,
    )? {
        let Some(url) = web::field(&row, 0).filter(|s| is_player(s) && !excluded(s)) else {
            continue;
        };
        let hint = web::field(&row, 1)
            .or_else(|| web::field(&row, 2))
            .unwrap_or("");
        if hint.len() <= 128 && !excluded(hint) {
            offers.push(serde_json::json!({"url":url, "quality":hint}), edition);
        }
    }
    if offers.pending.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(offers.pending)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tied_hosts_keep_ids_and_repeated_claims_cannot_extend_lifetime() {
        let mut out = Selections::default();
        for (id, end) in [("River001", 200), ("River002", 300), ("River001", 150)] {
            out.push(
                json!({"url":format!("https://vidoza.net/embed-{id}.html"),"lang":"de",
                "expiresAt":end,"quality":"720p"}),
                Edition::series(),
            );
        }
        assert_eq!(out.pending.len(), 2);
        assert_ne!(out.pending[0].key, out.pending[1].key);
        assert_ne!(out.pending[0].label, out.pending[1].label);
        assert_eq!(out.pending[0].language.as_deref(), Some("de"));
        assert_eq!(out.pending[0].expires_at, Some(150));
        assert!(
            out.pending
                .iter()
                .all(|t| t.url.is_none() && !t.cast && !t.download)
        );
    }

    #[test]
    fn no_downgrade_to_plain_files_or_other_kinds() {
        let mut out = Selections::default();
        for row in [
            json!({"url":"https://sendvid.com/embed/River001"}),
            json!({"url":"https://sendvid.com/file.mp4"}),
            json!({"url":"https://csst.online/embed/River001"}),
            json!({"url":"https://vidoza.net/embed-River001.html","drm":true}),
            json!({"url":"https://vidoza.net/embed-River001.html","expiresAt":0}),
        ] {
            out.push(row, Edition::movie());
        }
        assert!(out.pending.is_empty() && out.direct.is_empty());
        assert!(!supported(
            "https://sendvid.com/embed/River001",
            Edition::series(),
            false
        ));
        assert!(supported(
            "https://sendvid.com/embed/River001",
            Edition::series(),
            true
        ));
    }
}
