// SPDX-License-Identifier: Apache-2.0
//! Registered metadata routes. Public IDs come from the selected literal
//! player only. Never forward a server-provided header, session or redirect.
use super::{
    Player, TAU_VIDEO, VOXZER,
    literal::{Entry, Layout},
    page_scope, renditions,
};
use crate::{episode, web::Result};
use omnira_source_sdk::{capabilities::Failure, content::Track};
use serde::Deserialize;

fn endpoint(site: Player, page: &str) -> Result<String> {
    let key = site.asset(page).ok_or(Failure::Permission)?;
    if site.page(&key)? != page {
        return Err(Failure::Permission);
    }
    let path = if site == TAU_VIDEO {
        "api/video"
    } else if site == VOXZER {
        "list"
    } else {
        return Err(Failure::Permission);
    };
    let id = page.rsplit('/').next().ok_or(Failure::Permission)?;
    Ok(format!("{}/{path}/{id}", site.origin))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TauList {
    urls: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Video<'a> {
    label: &'a str,
    url: &'a str,
}

fn collect<'a>(
    site: Player,
    mut scope: episode::Coordinates,
    rows: impl Iterator<Item = Video<'a>>,
) -> Result<Vec<Track>> {
    let model = renditions::Player {
        origin: site.origin,
        name: site.name,
        layout: Layout::Jw,
        scope,
        fallback_height: None,
    };
    let mut tracks: Vec<Track> = Vec::new();
    for (i, row) in rows.enumerate() {
        if i >= 64 {
            return Err(Failure::InvalidResponse);
        }
        if !row.url.starts_with("https://")
            || row.label.len() > 128
            || row.label.chars().any(char::is_control)
            || site == VOXZER && !row.url.ends_with(".m3u8")
        {
            continue;
        }
        let entry = Entry::listed(&[("file", Some(row.url)), ("label", Some(row.label))]);
        let Some(track) = model.track(&entry, false) else {
            continue;
        };
        if renditions::same_item(&mut scope, &entry, &track)?
            && !tracks.iter().any(|t| t.url == track.url)
        {
            tracks.push(track);
        }
    }
    if tracks.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(tracks)
}

/// TauVideo.getUrl requests the same site's public URLs for the final
/// segment of the selected item. Reject a protected envelope and drop
/// individual private, malformed or script-bearing siblings.
pub fn tau_video(page: &str, get: impl FnOnce(&str, &str) -> Result<String>) -> Result<Vec<Track>> {
    let url = endpoint(TAU_VIDEO, page)?;
    let body = get(TAU_VIDEO.origin, &url)?;
    if body.len() > 65_536 {
        return Err(Failure::InvalidResponse);
    }
    let list: TauList = serde_json::from_str(&body).map_err(|_| Failure::InvalidResponse)?;
    if list.urls.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    let files = list
        .urls
        .iter()
        .filter_map(|record| Video::deserialize(record).ok())
        .filter(|file| !file.label.trim().is_empty());
    collect(TAU_VIDEO, (None, None), files)
}

/// PlayerVoxzer.getUrl maps /view/<id> to /list/<id>. The host supplies
/// the actual previous navigation to the same origin. Never replay a
/// response's headers to a media origin or scan arbitrary HTML for links.
pub fn voxzer(
    page: &str,
    view: &str,
    get: impl FnOnce(&str, &str) -> Result<String>,
) -> Result<Vec<Track>> {
    let url = endpoint(VOXZER, page)?;
    let scope = page_scope(view)?;
    let text = get(VOXZER.origin, &url)?;
    if text.len() > 65_536 || text.contains(['<', '>', '"', '\'', '\\']) {
        return Err(Failure::InvalidResponse);
    }
    let lines = text.lines().map(str::trim).filter(|s| !s.is_empty());
    if !lines
        .clone()
        .all(|s| s.starts_with("https://") && !s.chars().any(char::is_whitespace))
    {
        return Err(Failure::Unavailable);
    }
    collect(VOXZER, scope, lines.map(|url| Video { url, label: "" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_view_and_public_id_preserve_one_origin_and_scope() {
        let view = "https://player.voxzer.org/view/Quiet09";
        let list = endpoint(VOXZER, view).expect("Voxzer public view maps to its list");
        assert_eq!(list, "https://player.voxzer.org/list/Quiet09");
        assert_eq!(
            VOXZER.asset(view).as_deref(),
            Some("player1.view.p.Quiet09")
        );
        for denied in [
            "https://player.voxzer.org/list/Quiet09",
            "https://player.voxzer.org/e/Quiet09",
            "https://player.voxzer.org/view/Quiet09/",
            "https://player.voxzer.org/view/Quiet09?s=1",
            "https://player.voxzer.org.invalid/view/Quiet09",
            "https://player.voxzer.org/view/login",
        ] {
            assert!(endpoint(VOXZER, denied).is_err());
        }
    }

    #[test]
    fn a_rejected_tau_sibling_never_consumes_another_approval() {
        let tracks = tau_video("https://tau-video.xyz/embed/Quiet09", |origin, url| {
            assert_eq!(origin, "https://tau-video.xyz");
            assert_eq!(url, "https://tau-video.xyz/api/video/Quiet09");
            Ok(r#"{"urls":[
                {"url":"https://media.example.org/blocked.mp4","label":"720p","headers":{}},
                {"url":"https://media.example.org/clear.mp4","label":"1080p"},
                {"url":"https://media.example.org/other.mp4?part=2","label":"480p"}
            ]}"#
            .into())
        })
        .expect("the clear Tau video survives rejected sibling rows");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].label, "1080p");
        assert!(tracks[0].seekable && !tracks[0].cast && !tracks[0].download);
        assert!(tau_video("https://tau-video.xyz/e/Quiet09.html", |_, _| panic!()).is_err());
    }
}
