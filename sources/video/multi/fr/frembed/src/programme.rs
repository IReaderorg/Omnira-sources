// SPDX-License-Identifier: Apache-2.0
//! Read only static public data, including Next's JSON framing. No execution.
use super::{Episode, Failure, Result, Value, number, public};
use std::{borrow::Cow, collections::BTreeMap};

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

fn sections(body: &str) -> Result<Value> {
    for part in body.split("<script").skip(1).take(192) {
        let Some((begin, _)) = part.split_once("</script>") else { continue };
        let Some((_, raw)) = begin.split_once('>') else { continue };
        if !raw.contains("seasons") && !raw.contains("initialSeasons") { continue; }
        let Some(text) = published(raw) else { continue };
        for field in ["\"initialSeasons\"", "\"seasons\""] {
            for (i, tag) in text.match_indices(field).take(8) {
                let rest = &text[i+tag.len()..];
                let Some(raw) = rest.trim_start().strip_prefix(':').map(str::trim_start)
                    .filter(|v| v.starts_with('[')) else { continue };
                let rows = serde_json::Deserializer::from_str(raw)
                    .into_iter::<Value>().next().transpose().map_err(|_| Failure::InvalidResponse)?;
                if let Some(rows) = rows
                    && rows.as_array().is_some_and(|entries| entries.iter().any(|v| {
                        v.get("sa").is_some() && v["episodes"].is_array()
                    }))
                { return Ok(rows); }
            }
        }
    }
    Err(Failure::Unavailable)
}

pub(super) fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
    let data = sections(body)?;
    let seasons = data.as_array().ok_or(Failure::InvalidResponse)?;
    if seasons.len() > 128 { return Err(Failure::InvalidResponse); }
    let mut availability = BTreeMap::new();
    let mut count = 0;
    for row in seasons {
        let n = number(&row["sa"]).filter(|&n| n <= 999_999).ok_or(Failure::InvalidResponse)?;
        let entries = row["episodes"].as_array().ok_or(Failure::InvalidResponse)?;
        count += entries.len();
        if count > 4096 { return Err(Failure::InvalidResponse); }
        for entry in entries {
            let number = number(&entry["epi"]).filter(|n| (1..=999_999).contains(n))
                .ok_or(Failure::InvalidResponse)?;
            let free = public(row) && public(entry) && entry["hasLinks"] == true;
            if availability.insert((n,number),free).is_some_and(|previous| previous != free) {
                return Err(Failure::Stale);
            }
        }
    }
    let mut out = Vec::new();
    for ((s,e), allowed) in availability {
        if !allowed { continue; }
        out.push(Episode {
            target: format!("{path}/{s}/{e}"),
            title: if s == 0 { format!("Hors-série {e}") } else { format!("Épisode {e}") },
            number: Some(e),
            season: (s > 0).then(|| (s,format!("Saison {s}"))),
        });
    }
    if out.is_empty() { return Err(Failure::Unavailable); }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_free_episodes_keep_their_published_numbers() {
        let html = r#"<script>self.__next_f.push([1,"5:{\"initialSeasons\":[{\"sa\":0,\"episodes\":[{\"epi\":4,\"hasLinks\":true},{\"epi\":5,\"hasVip\":true}]}]}"]);</script>"#;
        let rows = episodes("cloudstream/tv/7",html).unwrap();
        assert_eq!(rows.len(),1);
        assert_eq!(rows[0].target,"cloudstream/tv/7/0/4");
        assert_eq!(rows[0].season,None);
    }

    #[test]
    fn conflicting_public_flags_are_stale() {
        let html = r#"<script>{"seasons":[{"sa":1,"episodes":[{"epi":2,"hasLinks":true},{"epi":2,"hasLinks":false}]}]}</script>"#;
        assert!(matches!(episodes("cloudstream/tv/7",html),Err(Failure::Stale)));
    }
}
