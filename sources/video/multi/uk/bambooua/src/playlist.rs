// SPDX-License-Identifier: GPL-3.0-only
use europe_video::{Fail, Result, decode, https, text};
use omnira_regional_video::media;
use omnira_source_sdk::content::Track;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Choice {
    pub title: String,
    pub videos: BTreeMap<String, Track>,
}

fn number(title: &str) -> Option<u32> {
    let mut nums = title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty() && media::quality(token).is_none())
        .flat_map(|token| token.split(|c: char| !c.is_ascii_digit()))
        .filter(|s| !s.is_empty());
    let n: u32 = nums.next()?.parse().ok()?;
    (nums.next().is_none() && (1..=999_999).contains(&n)).then_some(n)
}

fn restricted(value: &Value) -> bool {
    let name = value["title"].as_str().unwrap_or_default().to_lowercase();
    [
        "drm",
        "license",
        "headers",
        "requiresLogin",
        "requiresAuth",
        "requiresSubscription",
        "requiresPayment",
        "cookie",
        "referer",
        "encrypted",
        "expired",
        "locked",
        "private",
        "restricted",
        "premium",
        "trailer",
    ]
    .iter()
    .any(|key| {
        !matches!(
            value.get(key),
            None | Some(Value::Null | Value::Bool(false))
        )
    }) || ["трейлер", "trailer", "спонсор", "promo"]
        .iter()
        .any(|s| name.contains(s))
}

fn playlist(body: &str) -> Result<Value> {
    let mut raw = None;
    for tag in body.split("<script").skip(1).take(128) {
        let Some((_, script)) = tag.split_once('>') else {
            continue;
        };
        let Some((script, _)) = script.split_once("</script>") else {
            continue;
        };
        for declaration in script.split("const playlist").skip(1) {
            let Some(candidate) = declaration.trim_start().strip_prefix('=') else {
                continue;
            };
            let (data, _) = candidate.split_once(';').ok_or(Fail::InvalidResponse)?;
            let data = data.trim();
            if !data.starts_with('[')
                || !data.ends_with(']')
                || data.len() > 320 * 1024
                || raw.replace(data).is_some()
            {
                return Err(Fail::InvalidResponse);
            }
        }
    }
    decode(raw.ok_or(Fail::Unavailable)?)
}

pub fn read(body: &str, movie: bool, selected: Option<u32>) -> Result<BTreeMap<u32, Choice>> {
    let json = playlist(body)?;
    let groups = json
        .as_array()
        .filter(|g| g.len() <= 24)
        .ok_or(Fail::InvalidResponse)?;
    let mut choices = BTreeMap::<u32, Choice>::new();
    let mut count = 0;
    for group in groups {
        if restricted(group) {
            continue;
        }
        let name = group["title"].as_str().unwrap_or_default();
        let lower = name.to_lowercase();
        let sub = lower.contains("субтитри");
        let dub = lower.contains("озвучення") || lower.contains("дубляж");
        if !movie && sub == dub {
            continue;
        }
        let fallback = if sub {
            "Субтитри"
        } else if dub {
            "Озвучення"
        } else {
            "BambooUA"
        };
        let label = media::label(name).unwrap_or(fallback);
        let folder = group["folder"].as_array().into_iter().flatten();
        for episode in movie.then_some(group).into_iter().chain(folder) {
            count += 1;
            if count > 1024 {
                return Err(Fail::InvalidResponse);
            }
            if restricted(episode) {
                continue;
            }
            let Some(file) = episode["file"].as_str().and_then(https) else {
                continue;
            };
            let path = file
                .split('?')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            if path.contains("be_sponsors.mp4") || !path.ends_with(".m3u8") {
                continue;
            }
            let title = episode["title"]
                .as_str()
                .and_then(|s| text(s, 512))
                .unwrap_or_default();
            let n = if movie {
                0
            } else if let Some(n) = number(title) {
                n
            } else {
                continue;
            };
            if selected.is_some_and(|v| v != n) {
                continue;
            }
            let slot = choices.entry(n).or_insert_with(|| Choice {
                title: title.to_owned(),
                ..Default::default()
            });
            if selected.is_none() {
                continue;
            }
            if let Some(mut track) = media::video(
                file,
                Some("hls"),
                label,
                media::quality(title).or_else(|| media::quality(name)),
                None,
                None,
                fallback,
            ) {
                if sub || dub {
                    track.edition = Some(fallback.into());
                }
                if slot
                    .videos
                    .get(&track.key)
                    .is_some_and(|other| other.url != track.url)
                {
                    return Err(Fail::InvalidResponse);
                }
                slot.videos.insert(track.key.clone(), track);
            }
        }
    }
    if choices.is_empty() && selected.is_some() {
        return Err(Fail::Stale);
    }
    Ok(choices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn episode_number_survives_different_order_dubs_and_sponsor_clips() {
        let html = r#"<script>const playlist = [
          {"title":"Озвучення","folder":[
            {"title":"1 серія","file":"https://cdn.example.org/be_sponsors.mp4"},
            {"title":"2 серія","file":"https://cdn.example.org/ep2.m3u8"}]},
          {"title":"Субтитри","folder":[
            {"title":"Серія 2","file":"https://cdn.example.org/ep2-sub.m3u8"},
            {"title":"Серія 1","file":"https://cdn.example.org/ep1-sub.m3u8"}]}];</script>"#;
        let list = read(html, false, None).expect("index the dubbed and subtitled episode folders");
        assert_eq!(list.len(), 2);
        assert!(list[&2].videos.is_empty());
        assert_eq!(
            read(html, false, Some(2)).expect("select both versions of episode two")[&2]
                .videos
                .len(),
            2
        );
        assert_eq!(
            read(html, false, Some(1)).expect("select episode one without the sponsor clip")[&1]
                .videos
                .len(),
            1
        );
        assert!(matches!(read(html, false, Some(3)), Err(Fail::Stale)));
    }

    #[test]
    fn never_promote_protected_or_ambiguous_data() {
        let html = r#"<script>const playlist = [{"drm":true,"file":"https://cdn.example.org/film.m3u8"}];</script>"#;
        assert!(
            read(html, true, None)
                .expect("read the playlist while excluding the protected film")
                .is_empty()
        );
        assert!(read(&html.repeat(2), true, None).is_err());
        assert_eq!(number("2 сезон 3 серія"), None);
        assert_eq!(number("2 сезон 3 серія 720p"), None);
        assert_eq!(number("Серія 2 [1080p]"), Some(2));
        assert_eq!(number("1080p"), None);
        assert_eq!(super::super::selection("ep-0/dorama/10-sky.html"), None);
        assert_eq!(super::super::selection("ep-3/cinema/10-sky.html"), None);
    }
}
