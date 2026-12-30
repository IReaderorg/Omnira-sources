// SPDX-License-Identifier: Apache-2.0
//! Public variants from the selected Flight player only.
use super::{flight, pair};
use omnira_regional_video::{
    episode, media, players,
    web::{self, Result},
};
use omnira_source_sdk::{capabilities::Failure, templates::playback::Links};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hasher},
};

type Voice = (Option<&'static str>, bool);

fn voice(label: &str) -> Voice {
    let lower = label.to_ascii_lowercase();
    let mut words = lower.split(|c: char| !c.is_ascii_alphanumeric());
    if words.clone().any(|word| {
        matches!(
            word,
            "sub" | "subs" | "subbed" | "subtitles" | "caption" | "captions" | "cc"
        )
    }) || !words.any(|word| matches!(word, "dub" | "dubbed" | "audio" | "voice"))
    {
        return (None, false);
    }
    media::audio_hint(label)
}

fn matches_item(selected: Option<(u32, u32)>, label: &str, file: &str) -> bool {
    if !players::public_hint(label) {
        return false;
    }
    let evidence = [label, file]
        .into_iter()
        .try_fold((None, None), episode::include);
    match selected {
        Some((season, n)) => {
            evidence.is_some_and(|found| episode::merge((Some(season), Some(n)), found).is_some())
        }
        None => evidence == Some((None, None)),
    }
}

pub(super) fn collect(page: &str, path: &str, data: &Value, links: &mut Links) -> Result<()> {
    let selected = if path.starts_with("watch/") {
        None
    } else {
        Some(
            path.strip_prefix("show/")
                .and_then(|s| s.split_once('/'))
                .and_then(|(_, tail)| pair(tail))
                .ok_or(Failure::Permission)?,
        )
    };
    let mut bindings = BTreeMap::<String, Option<Voice>>::new();
    let mut pending = Vec::new();
    let mut add = |src: &str, provider: &'static str, label: Option<&str>, hls: bool| {
        let Some(url) = web::direct_url(page, src) else {
            return;
        };
        if url.contains('?') || url.contains("/api/hydrax/") {
            return;
        }
        let label = label.unwrap_or_default();
        let binding = matches_item(selected, label, episode::filename(&url)).then(|| voice(label));
        let slot = bindings.entry(url.clone()).or_insert(binding);
        *slot = match (*slot, binding) {
            (Some((None, false)), claim) | (claim, Some((None, false))) => claim,
            (a, b) if a == b => a,
            _ => None,
        };
        if slot.is_some() {
            pending.push((url, provider, media::quality(label), hls));
        }
    };
    for server in data["servers"].as_array().into_iter().flatten().take(24) {
        // These flags select the Hydrax and embedded player APIs.
        if !server.is_object() || !flight::permitted(server) {
            continue;
        }
        let name = match server["key"].as_str() {
            Some("ra") => "Toonix Ani",
            Some("ad-hx") => "Toonix Sora",
            _ => <super::Registration as web::Web>::NAME,
        };
        if let Some(versions) = server["versions"].as_array().filter(|v| !v.is_empty()) {
            for version in versions.iter().take(16) {
                if flight::permitted(version)
                    && let Some(src) = version["src"].as_str()
                {
                    add(src, name, version["label"].as_str(), true);
                }
            }
        } else if let Some(src) = server["src"].as_str() {
            add(src, name, server["label"].as_str(), true);
        }
    }
    if let Some(src) = data["legacySrc"].as_str() {
        add(src, "Toonix Legacy", None, false);
    }
    // Inspect all bounded declarations before emitting at most 32 unique files.
    let mut accepted = 0;
    for (url, provider, quality, hls) in pending {
        let Some(Some((language, multiple))) = bindings.get(&url).copied() else {
            continue;
        };
        // Keep the historical key even when a version supplies new language metadata.
        let mut hash = DefaultHasher::new();
        hash.write(url.as_bytes());
        let Some(mut track) = media::video(
            &url,
            hls.then_some("hls"),
            provider,
            quality,
            None,
            None,
            &format!("{:x}", hash.finish()),
        ) else {
            continue;
        };
        bindings.remove(&url);
        track.language = language.map(str::to_owned);
        if multiple {
            track.edition = Some("Multi Audio".into());
        }
        links.add(track)?;
        accepted += 1;
        if accepted == 32 {
            break;
        }
    }
    if accepted == 0 {
        return Err(Failure::Unavailable);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_audio_does_not_depend_on_caption_or_filename_language() {
        assert_eq!(voice("English Sub 720p"), (None, false));
        assert_eq!(voice("Hindi Dub 720p"), (Some("hi"), false));
        assert_eq!(voice("Dual Audio"), (None, true));
        assert_eq!(voice("English"), (None, false));
        assert_eq!(voice("Hindi Dub English Sub"), (None, false));
    }

    #[test]
    fn version_and_file_must_agree_with_the_selected_item() {
        let show = Some((2, 3));
        assert!(matches_item(show, "Hindi Dub 720p", "episode-3.m3u8"));
        assert!(!matches_item(show, "Ep 3", "S1E03.m3u8"));
        assert!(!matches_item(show, "Episode 4", "opaque.m3u8"));
        assert!(!matches_item(show, "Preview 720p", "opaque.m3u8"));
        assert!(!matches_item(None, "Episode 3", "film.mp4"));
        assert!(matches_item(None, "English Audio", "film.mp4"));
    }
}
