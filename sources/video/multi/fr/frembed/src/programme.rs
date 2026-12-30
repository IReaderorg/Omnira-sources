// SPDX-License-Identifier: Apache-2.0
//! Read only static public data, including Next's JSON framing. No execution.
use super::{Episode, Failure, Kind, Result, Value, get, identity, number, public};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};

fn published(raw: &str) -> Option<Cow<'_, str>> {
    let line = raw.trim().trim_end_matches(';');
    if let Some(body) = line.strip_prefix("self.__next_f.push(") {
        let mut parts = serde_json::from_str::<Vec<Value>>(body.strip_suffix(')')?).ok()?;
        return match parts.get_mut(1)?.take() {
            Value::String(text) => Some(Cow::Owned(text)),
            _ => None,
        };
    }
    Some(Cow::Borrowed(line))
}

// Follow the containing JSON objects. A field search alone loses the
// identity and access flags attached to the seasons' parent.
fn seasons(value: &Value, id: u32) -> Result<Option<&Value>> {
    let mut found = None;
    match value {
        Value::Object(obj) => {
            for (key, child) in obj {
                let candidate = if matches!(key.as_str(), "initialSeasons" | "seasons")
                    && child
                        .as_array()
                        .is_some_and(|rows| rows.iter().any(|v| v.get("sa").is_some()))
                {
                    Some(child)
                } else {
                    seasons(child, id)?
                };
                if let Some(rows) = candidate {
                    if !public(value) || value.get("hasLinks").is_some_and(|v| v != true) {
                        return Err(Failure::Permission);
                    }
                    if value.get("tmdb").is_some_and(|v| number(v) != Some(id))
                        || found.is_some_and(|prev| prev != rows)
                    {
                        return Err(Failure::Stale);
                    }
                    found = Some(rows);
                }
            }
        }
        Value::Array(rows) => {
            for row in rows {
                if let Some(next) = seasons(row, id)? {
                    if found.is_some_and(|prev| prev != next) {
                        return Err(Failure::Stale);
                    }
                    found = Some(next);
                }
            }
        }
        _ => (),
    }
    Ok(found)
}

fn sections(body: &str, id: u32) -> Result<Value> {
    for part in body.split("<script").skip(1).take(192) {
        let Some((begin, _)) = part.split_once("</script>") else {
            continue;
        };
        let Some((_, raw)) = begin.split_once('>') else {
            continue;
        };
        if !raw.contains("seasons") && !raw.contains("initialSeasons") {
            continue;
        }
        let Some(text) = published(raw) else { continue };
        let document = serde_json::from_str::<Value>(&text);

        if let Ok(value) = document {
            if let Some(rows) = seasons(&value, id)? {
                return Ok(rows.clone());
            }
        } else {
            // Next payloads may contain multiple numbered JSON records.
            for line in text.lines().take(512) {
                let Some((prefix, payload)) = line.split_once(':') else {
                    continue;
                };
                if prefix.is_empty() || !prefix.bytes().all(|b| b.is_ascii_hexdigit()) {
                    continue;
                }
                if let Ok(value) = serde_json::from_str::<Value>(payload)
                    && let Some(rows) = seasons(&value, id)?
                {
                    return Ok(rows.clone());
                }
            }
        }
    }
    Err(Failure::Unavailable)
}

pub(super) fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
    let (Kind::Show, id) = identity(path).ok_or(Failure::Permission)? else {
        return Err(Failure::Permission);
    };
    let data = sections(body, id)?;
    availability(path, id, &data, |season| {
        let raw = get(&format!("/api/public/tv-show/{id}/season/{season}"))?;
        serde_json::from_str(&raw).map_err(|_| Failure::InvalidResponse)
    })
}

fn matches(row: &Value, id: u32, season: u32) -> bool {
    [("tmdb", id), ("sa", season)]
        .iter()
        .all(|&(field, expected)| row.get(field).is_none_or(|v| number(v) == Some(expected)))
}

fn has_flags(entry: &Value) -> bool {
    entry.get("hasLinks").is_some() || entry.get("hasVip").is_some()
}

fn availability(
    path: &str,
    id: u32,
    data: &Value,
    fetch_season: impl FnOnce(u32) -> Result<Value>,
) -> Result<Vec<Episode>> {
    let seasons = data.as_array().ok_or(Failure::InvalidResponse)?;
    if seasons.len() > 128 {
        return Err(Failure::InvalidResponse);
    }
    let mut availability = BTreeMap::new();
    let mut pending = None;
    let mut count = 0;
    let mut seen = BTreeSet::new();
    for row in seasons {
        let n = number(&row["sa"])
            .filter(|&n| n <= 999_999)
            .ok_or(Failure::InvalidResponse)?;
        if !matches(row, id, n) || !seen.insert(n) {
            return Err(Failure::Stale);
        }
        if !public(row) || row.get("hasLinks").is_some_and(|v| v != true) {
            continue;
        }
        let entries = match &row["episodes"] {
            Value::Array(entries) => Some(entries),
            Value::Null => None,
            _ => return Err(Failure::InvalidResponse),
        };
        count += entries.map_or(0, Vec::len);
        if count > 4096 {
            return Err(Failure::InvalidResponse);
        }
        // This public route is a fallback for a missing season map only.
        // An explicit empty list, denial, or any reported player flag wins.
        if entries.is_none_or(|items| {
            !items.is_empty()
                && items.iter().all(|e| {
                    number(&e["epi"]).is_some_and(|k| (1..=999_999).contains(&k))
                        && public(e)
                        && !has_flags(e)
                        && matches(e, id, n)
                })
        }) {
            if row["hasVip"] == true && row["hasLinks"] != true {
                continue;
            }
            // Never fan out across seasons or silently return a partial map.
            if pending.replace(n).is_some() {
                return Err(Failure::Unavailable);
            }
            continue;
        }
        let entries = entries.ok_or(Failure::InvalidResponse)?;
        include(&mut availability, id, n, entries)?;
    }
    if let Some(n) = pending {
        let response = fetch_season(n)?;
        let entries = response.as_array().ok_or(Failure::InvalidResponse)?;
        if count + entries.len() > 4096 {
            return Err(Failure::InvalidResponse);
        }
        include(&mut availability, id, n, entries)?;
    }
    let mut out = Vec::new();
    for ((s, e), allowed) in availability {
        if !allowed {
            continue;
        }
        out.push(Episode {
            target: format!("{path}/{s}/{e}"),
            title: if s == 0 {
                format!("Hors-série {e}")
            } else {
                format!("Épisode {e}")
            },
            number: Some(e),
            season: (s > 0).then(|| (s, format!("Saison {s}"))),
        });
    }
    if out.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(out)
}

fn include(
    availability: &mut BTreeMap<(u32, u32), bool>,
    id: u32,
    season: u32,
    entries: &[Value],
) -> Result<()> {
    for entry in entries {
        if !matches(entry, id, season) {
            return Err(Failure::Stale);
        }
        let episode = number(&entry["epi"])
            .filter(|n| (1..=999_999).contains(n))
            .ok_or(Failure::InvalidResponse)?;
        let free = public(entry) && entry["hasLinks"] == true;
        if availability
            .insert((season, episode), free)
            .is_some_and(|previous| previous != free)
        {
            return Err(Failure::Stale);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_free_episodes_keep_their_published_numbers() {
        let html = r#"<script>self.__next_f.push([1,"5:{\"initialSeasons\":[{\"sa\":0,\"episodes\":[{\"epi\":4,\"hasLinks\":true},{\"epi\":5,\"hasVip\":true}]}]}"]);</script>"#;
        let rows = episodes("cloudstream/tv/7", html).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].target, "cloudstream/tv/7/0/4");
        assert_eq!(rows[0].season, None);
    }

    #[test]
    fn conflicting_public_flags_are_stale() {
        let html = r#"<script>{"seasons":[{"sa":1,"episodes":[{"epi":2,"hasLinks":true},{"epi":2,"hasLinks":false}]}]}</script>"#;
        assert!(matches!(
            episodes("cloudstream/tv/7", html),
            Err(Failure::Stale)
        ));
    }

    #[test]
    fn one_unreported_season_uses_its_published_number() {
        let rows = serde_json::json!([
            {"sa": 1, "episodes": [{"epi": 4, "hasLinks": true}]},
            {"sa": 3, "episodes": [{"epi": 2}]}
        ]);
        let entries = availability("cloudstream/tv/7", 7, &rows, |season| {
            assert_eq!(season, 3);
            Ok(serde_json::json!([
                {"sa":3,"epi":2,"hasLinks":true},
                {"sa":3,"epi":4,"hasVip":true}
            ]))
        })
        .unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].target, "cloudstream/tv/7/3/2");
    }

    #[test]
    fn no_season_probe_for_denials_or_ambiguous_missing_maps() {
        for data in [
            serde_json::json!([{"sa":2,"episodes":[{"epi":1,"hasLinks":false}]}]),
            serde_json::json!([{"sa":2,"episodes":[{"epi":1,"hasVip":true}]}]),
            serde_json::json!([{"sa":2,"episodes":[]}]),
            serde_json::json!([{"sa":1},{"sa":2}]),
        ] {
            let result = availability("cloudstream/tv/7", 7, &data, |_| {
                panic!("unexpected request")
            });
            assert!(matches!(result, Err(Failure::Unavailable)));
        }
    }
}
