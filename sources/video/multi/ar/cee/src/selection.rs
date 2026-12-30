// SPDX-License-Identifier: GPL-3.0-or-later
//! No streams in indexes. Revalidate the exact choice at selection time.
use super::{
    BASE, Fail, KEY, NAME, Result, SHABAKATY, Value, checked_info, decimal, fetch, field, https,
    identity, number, renditions, rows, title, visible, work_info,
};
use omnira_regional_video::{episode, web::steps::FEATURE};
use omnira_source_sdk::{
    content::{MetadataValue, Page, Request, Track},
    templates::{
        media::{self, Edition},
        playback::load_links,
    },
};
use std::collections::{BTreeMap, BTreeSet};

type Episodes = BTreeMap<(u32, u32), u32>;

fn coordinates(entries: &[Value], parent: u32) -> Result<Episodes> {
    let mut ids = BTreeSet::new();
    let mut episodes = Episodes::new();
    for row in entries {
        if !visible(row) {
            continue;
        }
        let (Some(s), Some(e), Some(id)) = (
            number(&row["season"]),
            number(&row["episodeNummer"]),
            number(&row["nb"]),
        ) else {
            continue;
        };
        if s > 999_999 || e > 999_999 || id == parent {
            continue;
        }
        if episodes.get(&(s, e)) == Some(&id) {
            continue;
        }
        if episodes.insert((s, e), id).is_some() || !ids.insert(id) {
            return Err(Fail::Stale);
        }
    }
    Ok(episodes)
}

fn seasons(id: u32) -> Result<Episodes> {
    let raw = fetch(&format!("videoSeason/id/{id}"))?;
    coordinates(rows(&raw, 512)?, id)
}

fn server(handle: &str) -> Result<Track> {
    let mut track = Track::playback_server(KEY, "video", NAME, &format!("builtin.{KEY}.{handle}"))?;
    track.seekable = true;
    Ok(track)
}

pub(super) fn index(req: &Request) -> Result<Page> {
    let (category, id) = identity(&req.work_key)?;
    let series = category == "series";
    if series && !FEATURE.supported() {
        return Err(Fail::Unsupported);
    }
    let info = work_info(category, id)?;
    let edition = if series {
        Edition::series()
    } else {
        Edition::movie()
    };
    let mut page: Page = edition.work(&req.work_key, NAME, vec![]).into();
    page.work.metadata.insert(
        format!("omnira.playback.provider.{KEY}"),
        MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), BASE.to_owned())]),
        },
    );
    if !series {
        if req.cursor.is_some() {
            return Err(Fail::Stale);
        }
        let video = server(&format!("movie.{id}"))?;
        let part = edition.part(
            &id.to_string(),
            title(&info).ok_or(Fail::InvalidResponse)?,
            vec![edition.segment("main", vec![video])],
        );
        page.work.parts.push(part);
        return Ok(page);
    }
    let mut after = req.cursor.as_deref();
    for ((s, e), nb) in seasons(id)? {
        let key = format!("{id}.{s}.{e}.{nb}");
        if let Some(cursor) = after {
            if cursor == key {
                after = None;
            }
            continue;
        }
        if page.work.parts.len() == 128 {
            page.next_cursor = page.work.parts.last().map(|p| p.key.clone());
            break;
        }
        let video = server(&format!("steps.series.{key}"))?;
        let season = media::season(&format!("s{s}"), &format!("الموسم {s}"), Some(s));
        let part = edition.part_in(
            &season,
            &key,
            &format!("الموسم {s} - الحلقة {e}"),
            Some(&e.to_string()),
            vec![edition.segment("main", vec![video])],
        );
        if page
            .work
            .collections
            .last()
            .is_none_or(|c| c.key != season.key)
        {
            page.work.collections.push(season);
        }
        page.work.parts.push(part);
    }
    if after.is_some() || req.cursor.is_some() && page.work.parts.is_empty() {
        return Err(Fail::Stale);
    }
    if page.work.parts.is_empty() {
        return Err(Fail::Unavailable);
    }
    Ok(page)
}

struct Selected {
    edition: Edition<'static>,
    id: u32,
    info: Value,
    scope: episode::Coordinates,
}

fn selected(handle: &str) -> Result<Selected> {
    let target = handle
        .strip_prefix(&format!("builtin.{KEY}."))
        .ok_or(Fail::Permission)?;
    if let Some(movie) = target.strip_prefix("movie.") {
        let id = decimal(movie).ok_or(Fail::Permission)?;
        return Ok(Selected {
            edition: Edition::movie(),
            id,
            info: work_info("movie", id)?,
            scope: (None, None),
        });
    }
    let target = target
        .strip_prefix("steps.series.")
        .ok_or(Fail::Permission)?;
    if !FEATURE.supported() {
        return Err(Fail::Unsupported);
    }
    let mut values = target.split('.');
    let mut next = || values.next().and_then(decimal).ok_or(Fail::Permission);
    let (id, s, e, nb) = (next()?, next()?, next()?, next()?);
    if values.next().is_some() || s > 999_999 || e > 999_999 || id == nb {
        return Err(Fail::Permission);
    }
    work_info("series", id)?;
    if seasons(id)?.get(&(s, e)) != Some(&nb) {
        return Err(Fail::Stale);
    }
    let info = checked_info(nb)?;
    if !matches_episode(&info, (Some(s), Some(e))) {
        return Err(Fail::Stale);
    }
    Ok(Selected {
        edition: Edition::series(),
        id: nb,
        info,
        scope: (Some(s), Some(e)),
    })
}

// Season membership, the selected work and each optional sidecar are
// separate responses. A bare filename cannot overrule a different episode.
fn matches_episode(row: &Value, (season, episode): episode::Coordinates) -> bool {
    [
        ("season", season),
        ("episodeNummer", episode),
        ("episode", episode),
    ]
    .into_iter()
    .all(|(k, expected)| expected.is_none_or(|n| row[k].is_null() || number(&row[k]) == Some(n)))
}

fn language(name: &str) -> Option<&'static str> {
    match name.to_lowercase().as_str() {
        "arabic" | "العربية" | "عربية" | "عربي" | "العربيه" => Some("ar"),
        "english" | "الإنجليزية" | "الإنكليزية" => Some("en"),
        _ => None,
    }
}

fn resolution(row: &Value) -> Option<u32> {
    if let Some(height) = number(&row["resolution"]).filter(|n| *n <= 8640) {
        return Some(height);
    }
    // Both APIs also return display labels such as "HD 720". Leave
    // explicit dimensions and p-suffixed labels to the rendition parser.
    let mut values = field(row, "resolution")?
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(decimal)
        .filter(|n| matches!(n, 240 | 360 | 480 | 540 | 576 | 720 | 1080 | 1440 | 2160));
    let first = values.next()?;
    values.next().is_none().then_some(first)
}

fn callback(raw: &Value, caption: bool, scope: episode::Coordinates) -> Option<Value> {
    if !visible(raw) || !matches_episode(raw, scope) {
        return None;
    }
    let field_name = if caption { "file" } else { "videoUrl" };
    let src = raw[field_name].as_str()?;
    let local;
    let url = if src.starts_with('/') && !src.starts_with("//") && !src.contains([':', '@']) {
        local = format!("{BASE}{src}");
        https(&local)?
    } else {
        https(src)?
    };
    if !episode::agrees(scope, &[episode::filename(url)])
        || !omnira_regional_video::players::public_hint(url)
        || url.contains('?')
        || (!raw["url"].is_null() && raw["url"] != url && raw["url"] != src)
    {
        return None;
    }
    let mut row = raw.clone();
    row["url"] = url.into();
    // Only the top-level translations in the rechecked allVideoInfo record
    // identify accompanying captions. Never accept injected nested callbacks.
    row.as_object_mut()?.remove("subtitles");
    if caption {
        if let Some(ext) = field(raw, "extention") {
            let ext = ext.to_ascii_lowercase();
            if !matches!(ext.as_str(), "ass" | "srt" | "vtt")
                || !url.to_ascii_lowercase().ends_with(&format!(".{ext}"))
            {
                return None;
            }
        }
        // Cinemana supplies Arabic ASS captions without a display name.
        // Preserve an explicit language even for ASS.
        let name = field(raw, "name").or_else(|| {
            (SHABAKATY && field(raw, "extention")?.eq_ignore_ascii_case("ass")).then_some("العربية")
        })?;
        let code = language(name)
            .or_else(|| europe_video::language(name).filter(|s| s.len() <= 3))
            .unwrap_or("und");
        row["lang"] = code.into();
        row["label"] = name.into();
    } else {
        if let Some(height) = resolution(raw) {
            row["quality"] = height.into();
        }
        for key in ["lang", "language", "lang_code"] {
            if let Some(code) = field(raw, key).and_then(language) {
                row[key] = code.into();
            }
        }
    }
    Some(row)
}

pub(super) fn resolve(req: &Request, handle: &str) -> Result<Page> {
    let Selected {
        edition,
        id,
        info,
        scope,
    } = selected(handle)?;
    let files = fetch(&format!("transcoddedFiles/id/{id}"))?;
    let streams: Vec<_> = rows(&files, 128)?
        .iter()
        .rev()
        .filter_map(|row| callback(row, false, scope))
        .collect();
    let mut captions: Vec<_> = info["translations"]
        .as_array()
        .into_iter()
        .flatten()
        .take(128)
        .filter_map(|row| callback(row, true, scope))
        .collect();
    if SHABAKATY {
        captions.sort_by_key(|row| {
            match row["extention"]
                .as_str()
                .map(str::to_ascii_lowercase)
                .as_deref()
            {
                Some("ass") => 0,
                Some("vtt") => 1,
                Some("srt") => 2,
                _ => 3,
            }
        });
    }
    load_links(req, edition, NAME, |_, _, links| {
        renditions::proposals(&streams, &captions, links)?;
        Ok(None)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn reject_reused_ids_and_unbound_entries() {
        let episode = json!({"season":"1","episodeNummer":2,"nb":12});
        assert_eq!(
            coordinates(&[episode.clone(), episode.clone()], 42)
                .expect("episode")
                .len(),
            1
        );
        let shifted = json!({"season":2,"episodeNummer":2,"nb":12});
        assert_eq!(coordinates(&[episode, shifted], 42), Err(Fail::Stale));
        assert!(
            coordinates(
                &[
                    json!({"nb":12,"season":1}),
                    json!({"nb":42,"season":1,"episodeNummer":1})
                ],
                42
            )
            .expect("ignored entries")
            .is_empty()
        );
    }
    #[test]
    fn retain_explicit_languages_and_drop_misbound_sidecars() {
        let row = json!({"file":"/art/episode.ass","name":"English","extention":"ASS","season":2,"episode":5});
        let track = callback(&row, true, (Some(2), Some(5))).expect("matching episode");
        assert_eq!(track["lang"], "en");
        assert_eq!(track["url"], format!("{BASE}/art/episode.ass"));
        assert!(callback(&row, true, (Some(2), Some(4))).is_none());
        assert_eq!(resolution(&json!({"resolution":"HD 720"})), Some(720));
        assert_eq!(resolution(&json!({"resolution":"480 / 720"})), None);
        assert_eq!(resolution(&json!({"resolution":"1920x1080"})), None);
    }

    #[test]
    fn preserve_caption_identity_and_reject_conflicting_urls() {
        let mut row =
            json!({"file":"https://cdn.example.org/title.ass","name":"English","extention":"ASS"});
        assert_eq!(
            callback(&row, true, (None, None)).expect("named subtitle")["lang"],
            "en"
        );
        row["url"] = json!("https://cdn.example.org/other.ass");
        assert_eq!(callback(&row, true, (None, None)), None);
        assert_eq!(
            callback(
                &json!({"videoUrl":"https://cdn.example.org/a.mp4","drm":true}),
                false,
                (None, None)
            ),
            None
        );
    }
}
