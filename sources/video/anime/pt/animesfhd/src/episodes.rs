// SPDX-License-Identifier: GPL-3.0-or-later
use super::{BASE, Fail, Result, Value, clear, fetch, id, number, text};
use omnira_source_sdk::{
    content::{MetadataValue, Page, Request, Track},
    templates::media::{Edition, season},
};
use std::collections::BTreeMap;

fn audio(row: &Value) -> Option<&'static str> {
    voice(row["audio"].as_str()?)
}

fn edition_label(body: &Value) -> Option<&'static str> {
    audio(&body["seo"]).or_else(|| voice(body["series"]["category"].as_str()?))
}

fn voice(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "dublado" => Some("Dublado"),
        "legendado" => Some("Legendado"),
        _ => None,
    }
}

fn alternate(first: &Value, root: u64) -> Option<(u64, &'static str)> {
    let versions = first["versions"].as_array().filter(|v| v.len() <= 256)?;
    let mut records = versions.iter().filter(|v| v["series_id"] == root);
    let original = records.next()?;
    let season = original["season"].as_u64()?;
    let part = original["part"].as_u64().unwrap_or(0);
    let own_audio = audio(original)?;
    if records.next().is_some()
        || !clear(original)
        || first["seo"]["season"].as_u64().is_some_and(|s| s != season)
        || audio(&first["seo"]).is_some_and(|a| a != own_audio)
    {
        return None;
    }
    let mut other = versions.iter().filter_map(|row| {
        let id = row["series_id"].as_u64()?;
        let label = audio(row)?;
        (id != 0
            && id != root
            && clear(row)
            && row["season"] == season
            && row["part"].as_u64().unwrap_or(0) == part
            && label != own_audio)
            .then_some((id, label))
    });
    let value = other.next()?;
    other.next().is_none().then_some(value)
}

fn page_key(cursor: &str) -> Option<(u64, u32, u64)> {
    let mut fields = cursor.split('.');
    let series = number(fields.next()?)?;
    let page = u32::try_from(number(fields.next()?)?).ok()?;
    let last = number(fields.next()?)?;
    (fields.next().is_none() && page <= 64).then_some((series, page, last))
}

fn order(v: &Value) -> Option<f64> {
    let value = &v["episode_number"];
    let n = value.as_f64().or_else(|| {
        let raw = value.as_str()?;
        let (whole, fraction) = raw
            .split_once('.')
            .map_or((raw, None), |(w, f)| (w, Some(f)));
        let digits = |s: &str| (1..=6).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit());
        if !digits(whole) || !fraction.is_none_or(digits) {
            return None;
        }
        raw.parse().ok()
    })?;
    (0.0..=999_999.0).contains(&n).then_some(n)
}

fn episode_title(ep: &Value) -> Option<&str> {
    ep["title"]
        .as_str()
        .and_then(|s| text(s, 256))
        .filter(|s| !s.contains("://"))
}

fn ordered(body: &Value) -> Result<Vec<&Value>> {
    let mut episodes: Vec<_> = body["episodes"]
        .as_array()
        .filter(|a| a.len() <= 200)
        .ok_or(Fail::InvalidResponse)?
        .iter()
        .filter(|item| clear(item))
        .collect();
    episodes.sort_by(|a, b| {
        order(a)
            .partial_cmp(&order(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(episodes)
}

pub(super) fn index(req: &Request) -> Result<Page> {
    let root = id(&req.work_key)?;
    let (series, page, last) = match req.cursor.as_deref() {
        None => (root, 1, 0),
        Some(value) => page_key(value).ok_or(Fail::Stale)?,
    };
    if series == root && page == 1 && last != 0 {
        return Err(Fail::Stale);
    }
    let first = fetch(root, 1)?;
    // Page one is already available. Revalidate the boundary before
    // following a second-page cursor left by an older series response.
    if series == root && page > 1 {
        if first["has_more"] != true {
            return Err(Fail::Stale);
        }
        if page == 2 {
            let tail = ordered(&first)?
                .into_iter()
                .rev()
                .filter(|ep| order(ep).is_some() || episode_title(ep).is_some())
                .find_map(|ep| ep["id"].as_u64().filter(|&id| id > 0));
            if tail != Some(last) {
                return Err(Fail::Stale);
            }
        }
    }
    let alt = alternate(&first, root);
    if series != root && alt.is_none_or(|pair| pair.0 != series) {
        return Err(Fail::Stale);
    }
    let later = if series == root && page == 1 {
        None
    } else {
        Some(fetch(series, page)?)
    };
    let body = later.as_ref().unwrap_or(&first);
    let season_number = first["seo"]["season"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| (1..=999_999).contains(n));
    let label = edition_label(body);
    if series == root
        && edition_label(&first)
            .zip(label)
            .is_some_and(|(a, b)| a != b)
    {
        return Err(Fail::Stale);
    }
    if (series != root && label != alt.map(|pair| pair.1))
        || first["seo"]["season"] != body["seo"]["season"]
        || first["mal"]["id"]
            .as_u64()
            .zip(body["mal"]["id"].as_u64())
            .is_some_and(|(a, b)| a != b)
    {
        return Err(Fail::Stale);
    }

    let episodes = ordered(body)?;
    let edition = Edition::anime();
    let mut work = edition.work(&req.work_key, "AnimesFHD", vec![]);
    work.metadata.insert(
        "omnira.playback.provider.animesfhd".into(),
        MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), BASE.into())]),
        },
    );
    let collection = season_number.map(|n| {
        let name = label.map_or_else(
            || format!("Temporada {n}"),
            |l| format!("Temporada {n} · {l}"),
        );
        season(&format!("season-{series}"), &name, Some(n))
    });
    let mut seen = BTreeMap::new();
    let mut tail = None;
    for ep in episodes {
        let Some(ep_id) = ep["id"].as_u64().filter(|n| *n > 0) else {
            continue;
        };
        if let Some(previous) = seen.insert(ep_id, order(ep)) {
            if previous != order(ep) {
                return Err(Fail::Stale);
            }
            continue;
        }
        if page > 1 && ep_id == last {
            return Err(Fail::Stale);
        }
        let number = order(ep).map(|v| v.to_string());
        let title = episode_title(ep);
        let name = match (title, number.as_ref()) {
            (Some(name), _) => name.to_string(),
            (None, Some(n)) => format!("Episódio {n}"),
            _ => continue,
        };
        let display = label.map_or_else(|| name.clone(), |s| format!("{name} · {s}"));
        let track = Track::playback_server(
            "animesfhd",
            "video",
            "AnimesFHD",
            &format!("builtin.animesfhd.{series}.{ep_id}"),
        )?;
        let mut part = edition.part(
            &format!("ep-{series}-{ep_id}"),
            &display,
            vec![edition.segment("main", vec![track])],
        );
        part.number = number;
        part.collection_key = collection.as_ref().map(|group| group.key.clone());
        work.parts.push(part);
        tail = Some(ep_id);
    }
    let tail = tail.ok_or(Fail::Unavailable)?;
    if let Some(group) = collection {
        work.collections.push(group);
    }
    let next_cursor = if body["has_more"] == true {
        if page == 64 {
            return Err(Fail::InvalidResponse);
        }
        Some(format!("{series}.{}.{tail}", page + 1))
    } else if series == root {
        alt.map(|(other, _)| format!("{other}.1.{tail}"))
    } else {
        None
    };
    Ok(Page { work, next_cursor })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn require_a_unique_partner_for_the_same_season_and_part() {
        let mut data = json!({"versions":[
            {"series_id":1,"season":2,"audio":"dublado"},
            {"series_id":2,"season":1,"audio":"legendado"},
            {"series_id":3,"season":2,"part":2,"audio":"legendado"},
            {"series_id":4,"season":2,"audio":"legendado"}
        ]});
        assert_eq!(alternate(&data, 1), Some((4, "Legendado")));
        data["versions"][1]["season"] = 2.into();
        assert_eq!(alternate(&data, 1), None);
        assert_eq!(alternate(&data, 5), None);
    }

    #[test]
    fn numeric_text_requires_one_finite_ordinal() {
        assert_eq!(order(&json!({"episode_number":"02.50"})), Some(2.5));
        for n in ["", "1.", "-1", "1e2", "1-2", "3.5.1", "NaN"] {
            assert_eq!(order(&json!({"episode_number":n})), None);
        }
    }

    #[test]
    fn no_query_or_unbounded_episode_cursor() {
        assert_eq!(page_key("2.4.5"), Some((2, 4, 5)));
        for raw in ["2.0.3", "2.65.3", "2.4.5?arg", "2.4.5.6"] {
            assert!(page_key(raw).is_none());
        }
    }
}
