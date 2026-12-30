// SPDX-License-Identifier: GPL-3.0-or-later
//! Plain publisher video elements only. No script, embed or separate DASH
//! audio/video reconstruction and no fabricated error links.
use crate::{ORIGINS, catalog, direct, numeric};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    host::utilities::html_rows,
};
use serde_json::{Value, json};

fn player_page(pair: &str) -> Result<String, Failure> {
    let (season, episode) = pair.split_once('.').ok_or(Failure::InvalidResponse)?;
    if !numeric(season) || !numeric(episode) {
        return Err(Failure::InvalidResponse);
    }
    Ok(format!("{}/en/play/{season}/{episode}", ORIGINS[0]))
}

fn video(src: &str, quality: Option<&str>) -> Option<Value> {
    let absolute;
    let src = if src.starts_with('/') {
        absolute = direct::home_href(src)?;
        absolute.as_str()
    } else {
        src
    };
    let path = src.split('?').next()?;
    if !src.starts_with("https://") || !(path.ends_with(".mp4") || path.ends_with(".m3u8")) {
        return None;
    }
    let mut link = direct::stream(src)?;
    if let Some(height) = quality
        .and_then(|s| s.trim_end_matches(['p', 'P']).parse::<u32>().ok())
        .filter(|v| (144..=4320).contains(v))
    {
        link["height"] = height.into();
    }
    Some(link)
}

const BLOCKED: &str = concat!(
    "[hidden],[disabled],[aria-disabled=true],.paywall,.locked,.trailer,.preview,[data-locked],",
    "[data-headers],[data-license],[data-cookie],[data-encrypted],[data-protected],[data-requires-login],",
    "[data-video-only],[data-audio-only],[data-split],[data-referer],[data-key]"
);

fn option(
    fields: &[Option<String>],
    season: &str,
    episode: &str,
    cue: bool,
) -> Result<Option<Value>, Failure> {
    let [
        src,
        quality,
        label,
        lang,
        kind,
        subtitle,
        mime,
        season_id,
        ep_id,
        flags @ ..,
    ] = fields
    else {
        return Err(Failure::InvalidResponse);
    };
    if season_id.as_deref().is_some_and(|id| id != season)
        || ep_id.as_deref().is_some_and(|id| id != episode)
    {
        return Err(Failure::Stale);
    }
    if flags
        .iter()
        .flatten()
        .any(|flag| !matches!(flag.as_str(), "0" | "false"))
    {
        return Err(Failure::Permission);
    }
    let Some(raw) = src.as_deref() else {
        return Ok(None);
    };
    if cue {
        if !matches!(kind.as_deref(), Some("captions" | "subtitles")) {
            return Ok(None);
        }
        let Some(tag) = subtitle.as_deref().filter(|s| direct::slug(s, 32)) else {
            return Ok(None);
        };
        let url = if raw.starts_with('/') {
            direct::home_href(raw)
        } else {
            raw.starts_with("https://").then(|| raw.into())
        };
        return Ok(url.map(|url| json!({"url":url,"lang":tag,"label":label,"type":mime})));
    }
    if kind.is_some() || subtitle.is_some() {
        return Ok(None);
    }
    let Some(mut link) = video(raw, quality.as_deref().or(label.as_deref())) else {
        return Ok(None);
    };
    if let Some(mime) = mime {
        let mime = mime
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let path = raw.split('?').next().unwrap_or_default();
        if !(path.ends_with(".mp4") && mime == "video/mp4"
            || path.ends_with(".m3u8")
                && matches!(
                    mime.as_str(),
                    "application/x-mpegurl" | "application/vnd.apple.mpegurl"
                ))
        {
            return Ok(None);
        }
    }
    if let Some(tag) = lang.as_deref().filter(|s| direct::slug(s, 32)) {
        link["language"] = tag.into();
    }
    Ok(Some(link))
}

fn controls(body: &str, selector: &str, limit: u32) -> Result<Vec<Vec<Option<String>>>, Failure> {
    // Keep each projection within the host's twelve-column limit. Both
    // queries use the identical snapshot, selector and row bound.
    let mut rows = html_rows(
        body,
        selector,
        &[
            ("", "src"),
            ("", "data-quality"),
            ("", "label"),
            ("", "lang"),
            ("", "kind"),
            ("", "srclang"),
            ("", "type"),
            ("", "data-season-id"),
            ("", "data-episode-id"),
        ],
        limit,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    if rows.is_empty() {
        return Ok(rows);
    }
    let restrictions = html_rows(
        body,
        selector,
        &[
            ("", "data-paid"),
            ("", "data-premium"),
            ("", "data-preview"),
            ("", "data-drm"),
            ("", "data-region-locked"),
            ("", "data-login-required"),
            ("", "data-trailer"),
        ],
        limit,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    if rows.len() != restrictions.len() {
        return Err(Failure::InvalidResponse);
    }
    for (row, flags) in rows.iter_mut().zip(restrictions) {
        row.extend(flags);
    }
    Ok(rows)
}

pub fn resolve(req: &Request, handle: &str) -> Result<Page, Failure> {
    direct::selected(req, handle, "anime", |s, links| {
        let body = catalog::get(&player_page(s)?)?;
        let (season, episode) = s.split_once('.').ok_or(Failure::InvalidResponse)?;
        let players = controls(&body, "video", 2)?;
        let [main] = players.as_slice() else {
            return Err(Failure::Unsupported);
        };
        for selector in [
            format!("video:is({BLOCKED})"),
            format!(
                ":is({BLOCKED},[data-premium],[data-login-required],[data-region-locked],[data-drm],[data-paid]) video"
            ),
        ] {
            if !html_rows(&body, &selector, &[("", "src")], 1)
                .map_err(|_| Failure::InvalidResponse)?
                .is_empty()
            {
                return Err(Failure::Permission);
            }
        }
        let mut videos: Vec<_> = option(main, season, episode, false)?.into_iter().collect();
        let mut captions = Vec::new();
        for (tag, cue) in [("source", false), ("track", true)] {
            // The src attribute on the media element takes precedence.
            if !cue && main[0].is_some() {
                continue;
            }
            for row in controls(&body, &format!("video > {tag}[src]:not({BLOCKED})"), 64)? {
                match option(&row, season, episode, cue) {
                    Ok(Some(value)) if cue => captions.push(value),
                    Ok(Some(value)) => videos.push(value),
                    Ok(None) | Err(Failure::Permission | Failure::Stale) => {}
                    Err(e) => return Err(e),
                }
            }
        }
        if videos.is_empty() {
            return Err(Failure::Unsupported);
        }
        direct::emit(&videos, &captions, links)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_video_and_web_playback_only() {
        assert_eq!(
            player_page("10.12").unwrap(),
            format!("{}/en/play/10/12", ORIGINS[0])
        );
        for invalid in ["10.12.13", "10.0", "10.example", "x.1"] {
            assert!(player_page(invalid).is_err());
        }
        assert_eq!(
            video("https://media.example.test/ep.mp4", Some("720p")).unwrap()["height"],
            720
        );
        for unsupported in [
            "https://media.example.test/segment.m4s",
            "https://media.example.test/split.mpd",
            "blob:video",
            "https://media.example.test/embed",
            "http://media.example.test/file.mp4",
        ] {
            assert!(video(unsupported, None).is_none());
        }
    }
}
