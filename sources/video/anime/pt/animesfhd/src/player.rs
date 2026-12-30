// SPDX-License-Identifier: GPL-3.0-or-later
use super::{BASE, Fail, Result, Value, clear, decode, get, https, number, renditions};
use europe_video::format_from_url;
use omnira_regional_video::media;
use omnira_source_sdk::{
    content::{Page, Request},
    templates::{
        media::Edition,
        playback::{Links, load_links},
    },
};

fn absolute(raw: &str) -> Option<String> {
    let url = if raw.starts_with("//") {
        format!("https:{raw}")
    } else if raw.starts_with('/') {
        format!("{BASE}{raw}")
    } else if raw.starts_with("https://") {
        raw.into()
    } else if !raw.contains(':') && !raw.starts_with(['.', '?', '#']) {
        format!("{BASE}/{raw}")
    } else {
        return None;
    };
    https(&url)?;
    renditions::candidate(&url)?;
    Some(url)
}

fn options(json: &Value, series: u64, episode: u64, links: &mut Links) -> Result<()> {
    let ep = &json["episode"];
    if ep["series_id"].as_u64() != Some(series) || (!ep["id"].is_null() && ep["id"] != episode) {
        return Err(Fail::Stale);
    }
    if !clear(json) || !clear(ep) {
        return Err(Fail::Unavailable);
    }
    let sources = json["sources"]
        .as_array()
        .filter(|v| v.len() <= 128)
        .ok_or(Fail::InvalidResponse)?;
    let mut videos = vec![];
    for source in sources {
        if source["native_video"] != true
            || !clear(source)
            || source["kind"].as_str().is_some_and(|v| {
                matches!(
                    v.to_ascii_lowercase().as_str(),
                    "embed" | "iframe" | "external"
                )
            })
        {
            continue;
        }
        let Some(url) = source["url"].as_str().and_then(absolute) else {
            continue;
        };
        let mut row = source.clone();
        row["url"] = url.into();
        if source["media_kind"] == "s6" {
            row["format"] = "hls".into();
        }
        if let Some(server) = source["label"].as_str().and_then(media::label) {
            row["server"] = server.into();
            if row["quality"].is_null()
                && row["resolution"].is_null()
                && let Some(height) = media::quality(server)
            {
                row["quality"] = height.into();
            }
        }
        let audio = source["audio"]
            .as_str()
            .map(|v| v.trim().to_ascii_lowercase());
        match audio.as_deref() {
            Some("dublado") => {
                row["edition"] = "Dublado".into();
                row["lang"] = "pt-BR".into();
            }
            Some("legendado") => {
                row["edition"] = "Legendado".into();
            }
            _ => (),
        }
        // The episode's Portuguese sidecar applies to every non-dubbed
        // native player, even when the optional audio label is absent.
        if audio.as_deref() != Some("dublado")
            && let Some(url) = ep["subtitle_url"].as_str().and_then(absolute)
            && matches!(format_from_url(&url), Some("vtt" | "srt"))
        {
            row["subtitles"] = serde_json::json!([{
                "url":url,"lang":"pt-BR","label":"Português"
            }]);
        }
        videos.push(row);
    }
    renditions::proposals(&videos, &[], links)
}

pub(super) fn links(req: &Request, handle: &str) -> Result<Page> {
    let (series, ep) = handle
        .strip_prefix("builtin.animesfhd.")
        .and_then(|h| h.split_once('.'))
        .ok_or(Fail::Permission)?;
    let series = number(series).ok_or(Fail::Permission)?;
    let ep = number(ep).ok_or(Fail::Permission)?;
    load_links(req, Edition::anime(), "AnimesFHD", |_, _, links| {
        let value: Value = decode(&get(&format!("{BASE}/api/episodes/{ep}"))?)?;
        options(&value, series, ep, links)?;
        Ok(None)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn audio_and_caption_eligibility_follow_the_native_video() {
        let data = json!({"episode":{"series_id":4, "subtitle_url":"/sidecar.vtt"},"sources":[
            {"native_video":true,"url":"//media.example.org/v.mp4","audio":" DUBLADO "},
            {"native_video":true,"kind":"embed","url":"/embed.mp4","audio":"legendado"},
            {"native_video":false,"url":"/other.mp4","audio":"legendado"},
            {"native_video":true,"drm":true,"url":"/restricted.mp4","audio":"legendado"}
        ]});
        let mut links = Links::default();
        options(&data, 4, 23, &mut links).expect("eligible native video for the selected series");
        let segment = links
            .segment(Edition::anime(), "main")
            .expect("native anime segment");
        assert_eq!(segment.tracks.len(), 1);
        assert_eq!(segment.tracks[0].language.as_deref(), Some("pt-BR"));
        assert!(matches!(
            options(&data, 5, 23, &mut Links::default()),
            Err(Fail::Stale)
        ));
    }

    #[test]
    fn no_insecure_or_mixed_authority() {
        assert_eq!(
            absolute("api/v/a").as_deref(),
            Some("https://animesfhd.net/api/v/a")
        );
        for value in [
            "//media.example.org@other.example.org/test",
            "http://example.org/t.mp4",
            "javascript:open()",
            "//127.0.0.1/a",
            "/../other",
        ] {
            assert!(absolute(value).is_none());
        }
    }
}
