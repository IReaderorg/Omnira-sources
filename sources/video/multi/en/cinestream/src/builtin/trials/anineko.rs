// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX 13903aa1, invokeAnineko (3985–4022). Only direct data-video
//! files can be proposed. An iframe or extractor URL is not itself media.
use super::{anime_direct, anizone};
use crate::renditions;
use omnira_source_sdk::{capabilities::Failure, host::utilities, templates::playback::Links};
use serde_json::{Value, json};

pub(super) const ORIGIN: &str = "https://anineko.to";
pub(super) const NAME: &str = "Anineko";
type Row = Vec<Option<String>>;

fn episode_page(name: &str, episode: u32, body: &Value) -> Result<String, Failure> {
    if !renditions::direct(body) || body.get("success").is_some_and(|v| v != true) {
        return Err(Failure::Unavailable);
    }
    let rows = body["results"]
        .as_array()
        .filter(|r| r.len() <= 128)
        .ok_or(Failure::InvalidResponse)?;
    let mut selected = None;
    for row in rows {
        if row["title"]
            .as_str()
            .and_then(anizone::normalized)
            .as_deref()
            != Some(name)
        {
            continue;
        }
        if !renditions::direct(row) || row["meta"].as_str().is_some_and(anizone::preview) {
            return Err(Failure::Unavailable);
        }
        let raw = row["url"].as_str().ok_or(Failure::InvalidResponse)?;
        let slug = raw
            .strip_suffix('/')
            .unwrap_or(raw)
            .strip_prefix('/')
            .ok_or(Failure::Permission)?;
        if slug.len() > 384
            || anizone::preview(slug)
            || slug.split('/').any(|part| {
                part.is_empty()
                    || part.starts_with("ep-")
                    || !part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            })
        {
            return Err(Failure::Permission);
        }
        if selected.replace(slug).is_some_and(|prev| prev != slug) {
            return Err(Failure::Unavailable);
        }
    }
    let slug = selected.ok_or(Failure::Unavailable)?;
    Ok(format!("{ORIGIN}/{slug}/ep-{episode}"))
}

// Only a literal public VTT and its own paired language are recognized.
// Do not unwrap a player, decode a nested stream or rewrite a signed URL.
fn cue(query: &str) -> Option<Value> {
    let mut vtt = None;
    let mut label = None;
    for pair in query.split('&') {
        let (field, value) = pair.split_once('=')?;
        match field {
            "sub" | "c1_file" if vtt.is_none() => vtt = Some((field, value)),
            "sub_1" | "c1_label" if label.is_none() => label = Some((field, value)),
            _ => return None,
        }
    }
    let (field, url) = vtt?;
    if !url.ends_with(".vtt") || url.contains('?') {
        return None;
    }
    let id = anime_direct::media_id(url)?;
    let lang = match label {
        Some((key, value))
            if matches!((field, key), ("sub", "sub_1") | ("c1_file", "c1_label"))
                && (2..=32).contains(&value.len())
                && value.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-') =>
        {
            value
        }
        Some(_) => return None,
        None => "und",
    };
    Some(json!({"url":url, "lang":lang,"id":id}))
}

fn files(episode: u32, rows: &[Row], links: &mut Links) -> Result<(), Failure> {
    let mut streams = Vec::new();
    let mut captions = Vec::new();
    for row in rows {
        let [
            Some(raw),
            tag,
            number,
            label,
            drm,
            preview,
            trailer,
            headers,
            proxy,
        ] = row.as_slice()
        else {
            continue;
        };
        if number
            .as_deref()
            .is_some_and(|n| super::coordinate(n) != Some(episode))
            || label.as_deref().is_some_and(anizone::preview)
            || headers.is_some()
            || [drm, preview, trailer, proxy]
                .iter()
                .any(|v| v.as_deref().is_some_and(|s| !matches!(s, "false" | "0")))
        {
            continue;
        }
        let Some(origin) = renditions::candidate(raw) else {
            continue;
        };
        let caption = raw.split_once('?').and_then(|(_, query)| cue(query));
        let identity = if caption.is_some() {
            raw.split('?').next().unwrap_or_default()
        } else {
            raw
        };
        let Some(id) = anime_direct::media_id(identity) else {
            continue;
        };
        let path = identity.split('?').next().unwrap_or_default();
        let file = path.rsplit('/').next().unwrap_or_default();
        if !anime_direct::same_episode(file, Some(episode))
            || label
                .as_deref()
                .is_some_and(|s| s.len() > 512 || !anime_direct::same_episode(s, Some(episode)))
        {
            continue;
        }
        let edition = match tag.as_deref().map(str::trim) {
            Some(s) if s.eq_ignore_ascii_case("sub") => Some("sub"),
            Some(s) if s.eq_ignore_ascii_case("dub") => Some("dub"),
            None => None,
            _ => continue,
        };
        let stream = json!({"id":id,"url":raw,"name":label,"server":NAME,"edition":edition});
        if !renditions::offered(std::slice::from_ref(&stream), &[origin]) {
            continue;
        }
        streams.push(stream);
        captions.push(caption);
    }
    // A segment's captions apply to all renditions. Never transfer a
    // different button's subtitle (including an embed's) to another file.
    let common = captions
        .first()
        .and_then(Option::as_ref)
        .filter(|c| captions.iter().all(|v| v.as_ref() == Some(*c)));
    let cues: &[Value] = common.map(std::slice::from_ref).unwrap_or_default();
    super::collect(&streams, cues, links)
}

pub(super) fn resolve(title: &str, id: &str, links: &mut Links) -> Result<(), Failure> {
    let episode = anime_direct::episode(id)?.ok_or(Failure::Unsupported)?;
    let name = anizone::normalized(title)
        .filter(|_| !anizone::preview(title))
        .ok_or(Failure::Unavailable)?;
    let search = utilities::query(&format!("{ORIGIN}/ajax/search"), "q", title)
        .map_err(|_| Failure::InvalidResponse)?;
    let page = {
        let body = super::get(&search)?;
        if body.len() > 256 * 1024 {
            return Err(Failure::InvalidResponse);
        }
        let rows: Value = serde_json::from_str(&body).map_err(|_| Failure::InvalidResponse)?;
        episode_page(&name, episode, &rows)?
    };
    let rows = utilities::html_rows(
        &super::get(&page)?,
        "button.server-video[data-video]",
        &[
            ("", "data-video"),
            ("span", ""),
            ("", "data-episode"),
            ("", ""),
            ("", "data-drm"),
            ("", "data-preview"),
            ("", "data-trailer"),
            ("", "data-headers"),
            ("", "data-proxy"),
        ],
        64,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    files(episode, &rows, links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::Edition;

    #[test]
    fn only_one_exact_public_work_can_select_an_episode() {
        let search =
            |hits: Value| episode_page("river light", 7, &json!({"success":true,"results":hits}));
        let exact = json!({"title":"River Light","url":"/show/river-light"});
        let page = search(json!([{"title":"River Light 2","url":"/show/sequel"},exact])).unwrap();
        assert_eq!(page, format!("{ORIGIN}/show/river-light/ep-7"));
        assert!(search(json!([exact,{"title":"River Light","url":"/show/remake"}])).is_err());
        for bad in [
            "/show/../bad",
            "//elsewhere.example.org/title",
            "/show/%2fprivate",
            "/show/other?name=river",
            "/show/river/ep-8",
            "/show/preview",
        ] {
            assert!(search(json!([{"title":"River Light","url":bad}])).is_err());
        }
        assert!(search(json!([{"title":"River Light Season 2","url":"/show/later"}])).is_err());
    }

    #[test]
    fn captions_belong_only_to_the_approved_direct_choices() {
        for bad in [
            "sub_1=fr&sub=https://cc.example.org/p1.vtt&sub=https://cc.example.org/p2.vtt",
            "sub=https://cc.example.org/file.vtt&c1_label=fr",
            "sub=https://cc.example.org/file.vtt&redirect=https://other.example.org/",
            "sub=http://cc.example.org/file.vtt",
            "sub=https://127.0.0.1/file.vtt",
        ] {
            assert!(cue(bad).is_none());
        }
        let rows = [
            button(
                "https://video.example.org/ep7.mp4?c1_file=https://cc.example.org/es.vtt&c1_label=es",
            ),
            button(
                "https://media.example.org/ep7.mp4?c1_file=https://cc.example.org/de.vtt&c1_label=de",
            ),
        ];
        let mut links = Links::default();
        files(7, &rows, &mut links).unwrap();
        let tracks = links.segment(Edition::anime(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 2);
        assert!(tracks.iter().all(|track| track.kind == "video"));
    }

    fn button(url: &str) -> Row {
        vec![
            Some(url.into()),
            Some("SUB".into()),
            Some("7".into()),
            Some("720p".into()),
            None,
            None,
            None,
            None,
            None,
        ]
    }

    #[test]
    fn an_embed_cannot_supply_captions_or_replace_a_direct_file() {
        let embedded = button(
            "https://player.example.org/embed/stream?sub=https://cc.example.org/foreign.vtt",
        );
        let mut stale = button("https://video.example.org/wrong.mp4");
        stale[2] = Some("17".into());
        let mut drm = button("https://video.example.org/locked.mp4");
        drm[4] = Some("true".into());
        let rows = [
            embedded,
            stale,
            drm,
            button("https://video.example.org/ep7.m3u8?sub=https://cc.example.org/de.vtt&sub_1=de"),
        ];
        assert!(matches!(
            files(7, &rows[..3], &mut Links::default()),
            Err(Failure::Unavailable)
        ));
        let mut links = Links::default();
        files(7, &rows, &mut links).unwrap();
        let tracks = links.segment(Edition::anime(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 2);
        assert!(tracks[0].adaptive);
        assert_eq!(tracks[1].language.as_deref(), Some("de"));
        assert_eq!(
            tracks[1].url.as_deref(),
            Some("https://cc.example.org/de.vtt")
        );
        assert!(tracks.iter().all(|track| !track.cast && !track.download));
    }
}
