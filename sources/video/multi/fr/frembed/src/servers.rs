// SPDX-License-Identifier: Apache-2.0
use super::{
    Api, Failure, Kind, Links, Result, Value, Web, get, identity, media, number, parse, positive,
    public, text, web,
};
use omnira_source_sdk::content::Track;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(super) struct Choice {
    id: u32,
    episode: Option<(u32, u32)>,
}

pub(super) fn choice(target: &str) -> Option<Choice> {
    if let Some((Kind::Movie, id)) = identity(target) {
        return Some(Choice { id, episode: None });
    }
    let (path, episode) = target.rsplit_once('/')?;
    let (path, season) = path.rsplit_once('/')?;
    let (Kind::Show, id) = identity(path)? else {
        return None;
    };
    let s = if season == "0" { 0 } else { positive(season)? };
    let e = positive(episode)?;
    (s <= 999_999 && e <= 999_999).then_some(Choice {
        id,
        episode: Some((s, e)),
    })
}

impl Choice {
    fn matches(self, row: &Value) -> bool {
        if row
            .get("tmdb")
            .is_some_and(|field| number(field) != Some(self.id))
        {
            return false;
        }
        for (key, wanted) in [
            ("sa", self.episode.map(|v| v.0)),
            ("epi", self.episode.map(|v| v.1)),
            ("season_number", self.episode.map(|v| v.0)),
            ("episode_number", self.episode.map(|v| v.1)),
        ] {
            if let Some(v) = row.get(key)
                && (wanted.is_none() || number(v) != wanted)
            {
                return false;
            }
        }
        true
    }
}

fn file(value: &str, name: &str, version: &str, quality: Option<u32>) -> Option<Track> {
    if !(value.starts_with("https://") || value.starts_with('/'))
        || value.contains(['?', '#', '%', '\\', '|', '@'])
    {
        return None;
    }
    let url = web::direct_url(&format!("{}/", Api::BASE), value)?;
    let lower = url.to_ascii_lowercase();
    if lower.contains("uqload")
        || lower.contains("/api/stream")
        || lower.contains("test-video")
        || lower.contains("test_video")
        || lower.split('/').any(|p| {
            matches!(
                p,
                "." | ".." | "embed" | "proxy" | "vip" | "preview" | "trailer"
            )
        })
    {
        return None;
    }
    let variant = match version.to_ascii_uppercase().as_str() {
        "VF" => "VF",
        "VOSTFR" => "VOSTFR",
        "VO" => "VO",
        _ => return None,
    };
    let label = media::label(name).unwrap_or(Api::NAME);
    let lang = (variant == "VF").then_some("fr");
    let host = url.strip_prefix("https://")?.split('/').next()?;
    let stable = format!("{variant}-{}", host.replace('.', "-"));
    if let Some(mut caption) =
        media::caption(&url, if variant == "VOSTFR" { "fr" } else { "und" }, None)
    {
        // The edition identifies the server choice. VF is a voice label,
        // so it says nothing about the language of a separate text file.
        caption
            .key
            .push_str(&format!(":{variant}:{}", label.replace(' ', "-")));
        caption.label = format!("{label} · {variant}");
        caption.edition = Some(variant.into());
        return Some(caption);
    }
    let quality = quality.or_else(|| {
        let name = lower.rsplit('/').next()?;
        media::quality(name).or_else(|| {
            name.split(|c: char| !c.is_ascii_alphanumeric())
                .find(|v| matches!(*v, "2160" | "1440" | "1080" | "720" | "480" | "360"))
                .and_then(|n| n.parse().ok())
        })
    });
    let mut track = media::video(&url, None, label, quality, None, lang, &stable)?;
    track.label.push_str(&format!(" · {variant}"));
    track.edition = Some(variant.into());
    Some(track)
}

// None means that an explicit, empty public links list may use the older
// series endpoint. Protected entries and unknown payloads never trigger it.
fn collect(body: &str, selected: Choice) -> Result<Option<Vec<Track>>> {
    let root = parse(body)?;
    let mut tracks = Vec::new();
    let mut seen = BTreeSet::new();
    let mut identities = BTreeSet::new();
    let mut empty = false;
    let mut listed = false;
    for row in [&root, &root["result"], &root["data"]]
        .into_iter()
        .filter(|v| v.is_object())
    {
        if !selected.matches(row) {
            return Err(Failure::Stale);
        }
        if !public(row) || row.get("hasLinks").is_some_and(|v| v != true) {
            return Err(Failure::Permission);
        }
        if let Some(list) = row.get("links") {
            let list = list.as_array().ok_or(Failure::InvalidResponse)?;
            if list.len() > 64 {
                return Err(Failure::InvalidResponse);
            }
            empty |= list.is_empty();
            listed |= !list.is_empty();
            let mut named = Vec::new();
            for (index, item) in list.iter().enumerate() {
                if !selected.matches(item) {
                    return Err(Failure::Stale);
                }
                if !public(item) || (!item["host"].is_null() && !public(&item["host"])) {
                    continue;
                }
                let host = &item["host"];
                let label = [&item["label"], &host["name"], &host["slug"]]
                    .into_iter()
                    .find_map(|name| text(name, 48).and_then(media::label));
                if [&item["label"], &host["name"], &host["slug"]]
                    .into_iter()
                    .filter_map(|v| v.as_str())
                    .any(|s| s.to_ascii_lowercase().contains("uqload"))
                {
                    continue;
                }
                let lang = match (item.get("lang"), item.get("version")) {
                    (Some(a), Some(b))
                        if !a
                            .as_str()
                            .zip(b.as_str())
                            .is_some_and(|(a, b)| a.trim().eq_ignore_ascii_case(b.trim())) =>
                    {
                        continue;
                    }
                    (Some(value), _) | (_, Some(value)) => {
                        let Some(value) = text(value, 16) else {
                            continue;
                        };
                        value
                    }
                    _ => "VF",
                };
                let Some(url) = text(&item["url"], 2048) else {
                    continue;
                };
                let quality = number(&item["quality"])
                    .filter(|q| (144..=4320).contains(q))
                    .or_else(|| text(&item["quality"], 32).and_then(media::quality))
                    .or_else(|| label.and_then(media::quality));
                let Some(mut track) = file(url, label.unwrap_or(Api::NAME), lang, quality) else {
                    continue;
                };
                if label.is_none() && track.kind == "video" {
                    track.server = Some(format!("Serveur {}", index + 1));
                }
                if seen.insert((url.to_owned(), lang.to_ascii_uppercase())) {
                    named.push(track);
                }
            }
            // Preserve all unambiguous keys. For same-host mirrors with an
            // identical label and quality, bind both alternatives to their
            // query-free public file, never to the displayed row number.
            let mut unique = BTreeSet::new();
            let duplicates: BTreeSet<_> = named
                .iter()
                .filter(|track| !unique.insert(track.key.clone()))
                .map(|track| track.key.clone())
                .collect();
            for mut track in named {
                if duplicates.contains(&track.key) {
                    use std::hash::{DefaultHasher, Hash, Hasher};
                    let mut hash = DefaultHasher::new();
                    track.url.hash(&mut hash);
                    track.key.push_str(&format!("-{:x}", hash.finish()));
                }
                if identities.insert(track.key.clone()) {
                    tracks.push(track);
                }
            }
            if !list.is_empty() {
                continue;
            }
        }
        // Legacy public responses supply one standalone link and/or slots.
        for (suffix, lang) in [("", "VF"), ("vostfr", "VOSTFR"), ("vo", "VO")] {
            for n in 1..=7 {
                let key = format!("link{n}{suffix}");
                let Some(url) = text(&row[key.as_str()], 2048) else {
                    continue;
                };
                listed = true;
                if let Some(t) = file(url, &format!("Serveur {n}"), lang, None)
                    && seen.insert((url.to_owned(), lang.to_owned()))
                    && identities.insert(t.key.clone())
                {
                    tracks.push(t);
                }
            }
        }
        if let Some(url) = text(&row["link"], 2048) {
            listed = true;
            let lang = text(&row["version"], 16).unwrap_or("VF");
            if let Some(t) = file(url, "Serveur", lang, None)
                && seen.insert((url.to_owned(), lang.to_owned()))
                && identities.insert(t.key.clone())
            {
                tracks.push(t);
            }
        }
    }
    if !tracks.iter().any(|t| t.kind == "video") {
        if !listed && empty {
            return Ok(None);
        }
        return Err(if listed {
            Failure::Unavailable
        } else {
            Failure::InvalidResponse
        });
    }
    // Preserve the server response's order within each group, with media
    // before optional text. Subtitle-only replies cannot advance playback.
    tracks.sort_by_key(|track| track.kind == "subtitle");
    let editions: BTreeSet<_> = tracks
        .iter()
        .filter(|t| t.kind == "video")
        .map(|t| t.edition.clone())
        .collect();
    tracks.retain(|t| t.kind != "subtitle" || editions.contains(&t.edition));
    Ok(Some(tracks))
}

pub(super) fn load(target: &str, links: &mut Links) -> Result<()> {
    let selected = choice(target).ok_or(Failure::Permission)?;
    let id = selected.id;
    let rows = match selected.episode {
        None => collect(&get(&format!("/api/films?id={id}&idType=tmdb"))?, selected)?,
        Some((s, e)) => {
            let primary = get(&format!("/api/public/v1/tv/{id}?sa={s}&epi={e}"))?;
            match collect(&primary, selected)? {
                None => collect(
                    &get(&format!("/api/series?id={id}&sa={s}&epi={e}&idType=tmdb"))?,
                    selected,
                )?,
                available => available,
            }
        }
    };
    for track in rows.ok_or(Failure::Unavailable)? {
        links.add(track)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_anonymous_fallback_on_denial_or_mismatch() {
        let choice = choice("cloudstream/tv/7/0/3").unwrap();
        for reply in [
            r#"{"tmdb":7,"sa":1,"epi":3,"links":[]}"#,
            r#"{"vip":true,"links":[]}"#,
            r#"{"status":403,"links":[]}"#,
            r#"{"result":{"links":[{"url":"https://media.example.org/movie.mp4","drm":true}]}}"#,
        ] {
            assert!(collect(reply, choice).is_err());
        }
        assert!(matches!(collect(r#"{"links":[]}"#, choice), Ok(None)));
        assert!(
            matches!(collect(r#"{"links":[{"url":"https://media.example.org/file.mp4","lang":"VF"}]}"#,choice),Ok(Some(ref v)) if v.len()==1)
        );
    }

    #[test]
    fn unnamed_server_keys_follow_the_public_file_not_the_list_position() {
        let selected = choice("cloudstream/movie/6").unwrap();
        let mut data = serde_json::json!({"links":[
            {"url":"https://media.example.org/a.mp4"},
            {"url":"https://media.example.org/b.mp4"},
            {"url":"https://media.example.org/vo.vtt","lang":"VO"}
        ]});
        let first = collect(&data.to_string(), selected).unwrap().unwrap();
        assert_eq!(first.len(), 2);
        assert_ne!(first[0].key, first[1].key);
        data["links"].as_array_mut().unwrap().swap(0, 1);
        let second = collect(&data.to_string(), selected).unwrap().unwrap();
        assert_eq!(first[0].key, second[1].key);
        assert_eq!(first[1].key, second[0].key);
    }

    #[test]
    fn named_and_legacy_caption_files_never_count_as_a_video() {
        let selected = choice("cloudstream/movie/6").unwrap();
        let result = collect(
            r#"{"links":[
            {"url":"https://files.test/film.vtt","lang":"VOSTFR","label":"Texte"},
            {"url":"https://files.test/frembed-test-video.mp4","label":"Test"},
            {"url":"https://files.test/film-720p.mp4","lang":"VOSTFR","label":"Libre"},
            {"url":"https://files.test/locked.srt","vip":true}
        ]}"#,
            selected,
        )
        .unwrap()
        .unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].label, "720p · VOSTFR");
        assert_eq!(result[1].kind, "subtitle");
        assert_eq!(result[1].language.as_deref(), Some("fr"));
        let legacy = collect(
            r#"{"link1":"https://files.test/movie.mp4","link2":"https://files.test/movie.srt"}"#,
            selected,
        )
        .unwrap()
        .unwrap();
        assert_eq!(legacy[1].language.as_deref(), Some("und"));
        for payload in [
            r#"{"links":[{"url":"https://files.test/alone.vtt"}]}"#,
            r#"{"link1vo":"https://files.test/test_video.mp4"}"#,
        ] {
            assert!(matches!(
                collect(payload, selected),
                Err(Failure::Unavailable)
            ));
        }
    }
}
