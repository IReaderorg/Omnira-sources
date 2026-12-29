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
    let path = src.split('?').next()?;
    if !src.starts_with("https://") || !(path.ends_with(".mp4") || path.ends_with(".m3u8")) {
        return None;
    }
    let mut link = direct::stream(src)?;
    if let Some(height) = quality
        .and_then(|s| s.trim_end_matches('p').parse::<u32>().ok())
        .filter(|v| (144..=4320).contains(v))
    {
        link["height"] = height.into();
    }
    Some(link)
}

pub fn resolve(req: &Request, handle: &str) -> Result<Page, Failure> {
    direct::selected(req, handle, "anime", |s, links| {
        let body = catalog::get(&player_page(s)?)?;
        let players = html_rows(
            &body,
            "video",
            &[
                ("", "src"),
                ("", "data-paid"),
                ("", "data-premium"),
                ("", "data-preview"),
                ("", "data-drm"),
                ("", "data-region-locked"),
                ("", "data-login-required"),
                ("", "data-trailer"),
            ],
            2,
        )
        .map_err(|_| Failure::InvalidResponse)?;
        let [main] = players.as_slice() else {
            return Err(Failure::Unsupported);
        };
        if main[1..]
            .iter()
            .flatten()
            .any(|v| !matches!(v.as_str(), "0" | "false"))
        {
            return Err(Failure::Permission);
        }
        let mut videos: Vec<_> = main[0]
            .as_deref()
            .and_then(|url| video(url, None))
            .into_iter()
            .collect();
        let mut captions = vec![];
        for r in html_rows(
            &body,
            "video > source[src],video > track[src]",
            &[
                ("", "src"),
                ("", "kind"),
                ("", "srclang"),
                ("", "label"),
                ("", "data-quality"),
            ],
            64,
        )
        .map_err(|_| Failure::InvalidResponse)?
        {
            let Some(src) = r[0].as_deref() else { continue };
            match r[1].as_deref() {
                Some("subtitles" | "captions") if src.starts_with("https://") => {
                    let lang = r[2].as_deref().filter(|s| direct::slug(s, 32));
                    captions.push(json!({"url":src,"lang":lang,"label":r[3]}));
                }
                None => {
                    if let Some(track) = video(src, r[4].as_deref().or(r[3].as_deref())) {
                        videos.push(track);
                    }
                }
                _ => {}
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
