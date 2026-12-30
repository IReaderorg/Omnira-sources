// SPDX-License-Identifier: GPL-3.0-or-later
use super::{
    Fail, Hackstore, Result, Site, Value, Work, array, data, excluded, numeric, public, text, title,
};
use film_controls::frames::Frames;
use omnira_regional_video::{episode, web::steps};
use omnira_source_sdk::{
    content::{MetadataValue, Page, Request, Track},
    templates::media::{self, Edition},
};
use std::collections::{BTreeMap, BTreeSet};

struct Choice {
    key: String,
    id: u32,
    title: String,
    coordinates: Option<(u32, u32)>,
}

impl Work<'_> {
    fn edition(self) -> Edition<'static> {
        match self.kind() {
            "movie" => Edition::movie(),
            "series" => Edition::series(),
            _ => Edition::anime(),
        }
    }

    fn choices(self, expected: Option<u32>) -> Result<Vec<Choice>> {
        let item = self.read()?;
        let parent = numeric(&item["_id"])?;
        if expected.is_some_and(|id| id != parent) {
            return Err(Fail::Stale);
        }
        let key = format!("{}.{}.{parent}", self.section, self.slug);
        if self.kind() == "movie" {
            return Ok(vec![Choice {
                key,
                id: parent,
                title: title(&item).ok_or(Fail::InvalidResponse)?.to_owned(),
                coordinates: None,
            }]);
        }
        let entries = data(&format!("episodes?post_id={parent}"))?;
        let mut ids = BTreeSet::from([parent]);
        let mut seasons = BTreeMap::new();
        for row in array(&entries, 512)? {
            if !public(row) {
                continue;
            }
            let (Ok(id), Ok(s), Ok(e)) = (
                numeric(&row["_id"]),
                numeric(&row["season_number"]),
                numeric(&row["episode_number"]),
            ) else {
                continue;
            };
            if s > 999999 || e > 999999 || row["title"].as_str().is_some_and(excluded) {
                continue;
            }
            if seasons.contains_key(&(s, e)) || !ids.insert(id) {
                return Err(Fail::Stale);
            }
            seasons.insert(
                (s, e),
                Choice {
                    key: format!("{key}.{s}.{e}.{id}"),
                    id,
                    coordinates: Some((s, e)),
                    title: title(row).map_or_else(|| format!("Episodio {e}"), str::to_owned),
                },
            );
        }
        Ok(seasons.into_values().collect())
    }
}

pub(super) fn index(req: &Request) -> Result<Page> {
    if !steps::FEATURE.supported() {
        return Err(Fail::Unsupported);
    }
    let work = Work::parse(&req.work_key)?;
    let edition = work.edition();
    let mut page: Page = edition.work(&req.work_key, Hackstore::NAME, vec![]).into();
    page.work.metadata.insert(
        "omnira.playback.provider.hackstore".into(),
        MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), Hackstore::BASE.into())]),
        },
    );
    let mut after = req.cursor.as_deref();
    for entry in work.choices(None)? {
        if let Some(previous) = after {
            if previous == entry.key {
                after = None;
            }
            continue;
        }
        if page.work.parts.len() == 128 {
            page.next_cursor = page.work.parts.last().map(|p| p.key.clone());
            break;
        }
        let handle = format!("builtin.hackstore.steps.{}", entry.key);
        let mut server = Track::playback_server("hackstore", "video", Hackstore::NAME, &handle)?;
        server.seekable = true;
        let segments = vec![edition.segment("main", vec![server])];
        let part = if let Some((s, e)) = entry.coordinates {
            let group = media::season(&format!("s{s}"), &format!("Temporada {s}"), Some(s));
            let part = edition.part_in(
                &group,
                &entry.key,
                &entry.title,
                Some(&e.to_string()),
                segments,
            );
            if page
                .work
                .collections
                .last()
                .is_none_or(|v| v.key != group.key)
            {
                page.work.collections.push(group);
            }
            part
        } else {
            edition.part(&entry.key, &entry.title, segments)
        };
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

fn selected(raw: &str) -> Result<(Work<'_>, u32)> {
    let parts: Vec<_> = raw.split('.').take(7).collect();
    if parts.len() < 3 {
        return Err(Fail::Permission);
    }
    let item = Work::new(parts[0], parts[1])?;
    let mut numbers = parts[2..].iter().map(|s| {
        s.parse::<u32>()
            .ok()
            .filter(|n| *n > 0 && n.to_string() == *s)
            .ok_or(Fail::Permission)
    });
    let id = numbers.next().ok_or(Fail::Permission)??;
    match (item.kind(), parts.len()) {
        ("movie", 3) => {}
        ("anime" | "series", 6) => {
            for n in numbers {
                n?;
            }
        }
        _ => return Err(Fail::Permission),
    }
    Ok((item, id))
}

fn add(frames: &mut Frames, body: &Value, scope: episode::Coordinates, kind: &str) -> Result<()> {
    for row in array(body, 128)? {
        if !public(row) {
            continue;
        }
        let Some(url) = row["url"]
            .as_str()
            .filter(|s| s.starts_with("https://") && !s.contains(['?', '#', '@', '%', '\\']))
        else {
            continue;
        };
        let hint = ["server", "quality"]
            .into_iter()
            .filter_map(|k| text(row[k].as_str()?, 96))
            .collect::<Vec<_>>()
            .join(" ");
        if !excluded(&hint) && episode::agrees(scope, &[&hint, episode::filename(url)]) {
            frames.push(url, &hint, kind);
        }
    }
    Ok(())
}

// Upstream sends both lists to loadExtractor. These are references only.
// Never follow links here, interpret magnets or enable file downloads.
pub(super) fn open(req: &Request, handle: &str) -> Result<Page> {
    let key = handle
        .strip_prefix("builtin.hackstore.steps.")
        .ok_or(Fail::Permission)?;
    if !steps::FEATURE.supported() {
        return Err(Fail::Unsupported);
    }
    let (work, id) = selected(key)?;
    let entry = work
        .choices(Some(id))?
        .into_iter()
        .find(|entry| entry.key == key)
        .ok_or(Fail::Stale)?;
    let scope = entry
        .coordinates
        .map_or((None, None), |(s, e)| (Some(s), Some(e)));
    let mut frames = Frames::default();
    let mut failure = Fail::Unavailable;
    for endpoint in ["player", "downloads"] {
        let result = data(&format!("{endpoint}?post_id={}", entry.id))
            .and_then(|v| add(&mut frames, &v, scope, work.kind()));
        if let Err(err) = result {
            let stop = !steps::missing(&err);
            failure = err;
            if stop {
                break;
            }
        }
    }
    match frames.selected(req, work.edition(), Hackstore::NAME) {
        Err(Fail::Unavailable) => Err(failure),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_unbound_player_or_coerced_identity() {
        for key in [
            "movies.rio.1",
            "animes.lago.7.1.3.48",
            "tvshows.puente.7.2.1.9",
        ] {
            assert!(selected(key).is_ok());
        }
        for key in [
            "movies.rio.0",
            "animes.lago.7",
            "movies.rio.1.2.3.4",
            "tvshows.rio.7.2.1.09",
            "movies.x?post_id=1.2",
        ] {
            assert!(selected(key).is_err());
        }
    }
}
