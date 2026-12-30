// SPDX-License-Identifier: GPL-3.0-only
//! Nuxt data is a flat JSON value table. Only follow the typed fields needed
//! for the selected work. Negative sentinels and invalid references stay empty.
use super::{Fail, Result, Work, text};
use europe_video::{decode, https};
use omnira_regional_video::media;
use omnira_source_sdk::content::Track;
use serde_json::Value;
use std::collections::BTreeMap;

pub fn script<'a>(html: &'a str, markers: &[&str]) -> Result<&'a str> {
    let mut found = None;
    for tag in html.split("<script").skip(1).take(128) {
        let Some((attrs, rest)) = tag.split_once('>') else {
            continue;
        };
        if !attrs
            .split_ascii_whitespace()
            .any(|attr| markers.contains(&attr))
        {
            continue;
        }
        let (body, _) = rest.split_once("</script>").ok_or(Fail::InvalidResponse)?;
        if body.len() > 768 * 1024 || found.replace(body.trim()).is_some() {
            return Err(Fail::InvalidResponse);
        }
    }
    found.ok_or(Fail::Unavailable)
}

struct Table(Vec<Value>);

impl Table {
    fn get<'a>(&'a self, value: &'a Value) -> Option<&'a Value> {
        if value.is_number() {
            self.0.get(usize::try_from(value.as_u64()?).ok()?)
        } else {
            Some(value)
        }
    }

    fn field<'a>(&'a self, item: &'a Value, name: &str) -> Option<&'a Value> {
        self.get(item.get(name)?).filter(|v| !v.is_null())
    }

    fn number(&self, item: &Value) -> Option<u32> {
        let value = self.field(item, "number")?;
        let n = value
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .or_else(|| value.as_str()?.parse::<u32>().ok())?;
        (1..=999_999).contains(&n).then_some(n)
    }

    fn open(&self, obj: &Value) -> bool {
        obj.is_object()
            && ![
                "adult",
                "isAdult",
                "premium",
                "isPremium",
                "requiresLogin",
                "subscription",
                "drm",
                "encrypted",
                "licenseUrl",
                "headers",
                "trailerOnly",
                "locked",
                "expired",
                "private",
                "restricted",
            ]
            .iter()
            .any(|key| {
                // An absent flag is optional. A present but broken table
                // reference cannot establish that the choice is public.
                obj.get(*key).is_some_and(|reference| {
                    self.get(reference).is_none_or(|v| {
                        !matches!(v, Value::Null | Value::Bool(false)) && v != 0 && v != ""
                    })
                })
            })
    }

    fn content(&self) -> Result<&Value> {
        let mut roots = self
            .0
            .iter()
            .filter_map(Value::as_object)
            .flat_map(|m| m.iter())
            .filter(|(name, _)| name.starts_with("content-"));
        let (_, pointer) = roots.next().ok_or(Fail::Unavailable)?;
        if roots.next().is_some() {
            return Err(Fail::InvalidResponse);
        }
        let wrapper = self.get(pointer).ok_or(Fail::InvalidResponse)?;
        let work = self.field(wrapper, "data").unwrap_or(wrapper);
        if !self.open(wrapper) || !self.open(work) {
            return Err(Fail::Permission);
        }
        Ok(work)
    }

    fn sources(&self, providers: &Value) -> Result<Vec<Track>> {
        let map = providers.as_object().ok_or(Fail::InvalidResponse)?;
        if !self.open(providers) {
            return Err(Fail::Permission);
        }
        if map.len() > 24 {
            return Err(Fail::InvalidResponse);
        }
        let mut picked = BTreeMap::new();
        let mut count = 0_u32;
        for (label, index) in map {
            let Some(group) = self.get(index).and_then(Value::as_array) else {
                continue;
            };
            for value in group {
                count += 1;
                if count > 48 {
                    return Err(Fail::InvalidResponse);
                }
                let Some(source) = self.get(value).filter(|s| self.open(s)) else {
                    continue;
                };
                let Some(url) = self
                    .field(source, "link")
                    .and_then(Value::as_str)
                    .and_then(https)
                else {
                    continue;
                };
                if !url
                    .split('?')
                    .next()
                    .is_some_and(|s| s.to_ascii_lowercase().ends_with(".m3u8"))
                {
                    continue;
                }
                let voice = self
                    .field(source, "name")
                    .and_then(Value::as_str)
                    .and_then(media::label)
                    .or_else(|| media::label(label))
                    .unwrap_or("Kinostrain");
                let Some(host) = url
                    .strip_prefix("https://")
                    .and_then(|s| s.split_once('/'))
                    .map(|p| p.0)
                else {
                    continue;
                };
                let id = host.replace('.', "_");
                if media::label(&id).is_none() {
                    continue;
                }
                if let Some(track) = media::video(
                    url,
                    Some("hls"),
                    voice,
                    media::quality(voice),
                    None,
                    None,
                    &id,
                ) {
                    picked.entry(track.key.clone()).or_insert(track);
                }
            }
        }
        Ok(picked.into_values().collect())
    }
}

#[derive(Default)]
pub struct Parts {
    pub titles: BTreeMap<u32, String>,
    pub selected: Vec<Track>,
}

pub fn parts(html: &str, work: Work<'_>, selected: Option<u32>) -> Result<Parts> {
    let raw = script(html, &["id=\"__NUXT_DATA__\"", "id='__NUXT_DATA__'"])?;
    let table = Table(decode(raw)?);
    if table.0.len() > 32_768 {
        return Err(Fail::InvalidResponse);
    }
    let content = table.content()?;
    if let Some(slug) = table.field(content, "slug").and_then(Value::as_str)
        && slug != work.slug()
    {
        return Err(Fail::Stale);
    }
    let rows = table
        .field(content, "seasons")
        .and_then(Value::as_array)
        .ok_or(Fail::Unavailable)?;
    if rows.len() > 128 {
        return Err(Fail::InvalidResponse);
    }
    let mut result = Parts::default();
    let mut found = false;
    for pointer in rows {
        let Some(row) = table.get(pointer).filter(|s| table.open(s)) else {
            continue;
        };
        let Some(players) = table.field(row, "playerData").filter(|p| table.open(p)) else {
            continue;
        };
        match work {
            Work::Movie(_) => {
                let data = match players.get("1") {
                    Some(pointer) => table.get(pointer).ok_or(Fail::InvalidResponse)?,
                    None => players,
                };
                let sources = table.sources(data)?;
                if !sources.is_empty() {
                    if found {
                        return Err(Fail::InvalidResponse);
                    }
                    found = true;
                    result.titles.insert(
                        0,
                        table
                            .field(content, "name")
                            .and_then(Value::as_str)
                            .and_then(|s| text(s, 512))
                            .unwrap_or("Фільм")
                            .into(),
                    );
                    if selected == Some(0) {
                        result.selected = sources;
                    }
                }
            }
            Work::Series(_, season) if table.number(row) == Some(season) => {
                if found {
                    return Err(Fail::InvalidResponse);
                }
                found = true;
                let entries = table
                    .field(row, "episodes")
                    .and_then(Value::as_array)
                    .ok_or(Fail::Unavailable)?;
                if entries.len() > 512 {
                    return Err(Fail::InvalidResponse);
                }
                for value in entries {
                    let Some(ep) = table.get(value).filter(|v| table.open(v)) else {
                        continue;
                    };
                    let Some(n) = table.number(ep) else { continue };
                    let Some(data) = table
                        .field(players, &n.to_string())
                        .filter(|v| table.open(v))
                    else {
                        continue;
                    };
                    if selected.is_some_and(|number| number != n) {
                        continue;
                    }
                    let sources = table.sources(data)?;
                    if sources.is_empty() {
                        continue;
                    }
                    let title = table
                        .field(ep, "name")
                        .and_then(Value::as_str)
                        .and_then(|v| text(v, 512))
                        .map(str::to_owned)
                        .unwrap_or_else(|| format!("Серія {n}"));
                    if result.titles.insert(n, title).is_some() {
                        return Err(Fail::InvalidResponse);
                    }
                    if selected == Some(n) {
                        result.selected = sources;
                    }
                }
            }
            Work::Series(..) => {}
        }
    }
    if selected.is_some_and(|n| !result.titles.contains_key(&n)) {
        return Err(Fail::Stale);
    }
    if result.titles.is_empty() {
        return Err(Fail::Unavailable);
    }
    Ok(result)
}
