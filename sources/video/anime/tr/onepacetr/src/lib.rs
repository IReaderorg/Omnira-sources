// SPDX-License-Identifier: GPL-3.0-or-later
//! Public Strapi season rows only. No static lists, script-only servers or file exchange.
use bigbull_public::{
    Players,
    api::{expiry, name, parse, public, slug},
};
use europe_video::{Fail, Result, get};
use omnira_regional_video::{Guest, Site, routing};
use omnira_source_sdk::{
    content::{MetadataValue, Page, Request, Track},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
    templates::media::{Edition, season},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

struct Seasons;
const FIELDS: &str =
    "fields[0]=name&fields[1]=number&fields[2]=slug&populate[image][fields][0]=url";

fn number(item: &Value) -> Option<u32> {
    item["number"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .or_else(|| u32::try_from(item["number"].as_u64()?).ok())
        .filter(|n| (1..=999999).contains(n))
}

fn card(item: &Value) -> Option<BookItem> {
    let part = slug(item["slug"].as_str()?)?;
    let title = name(item["name"].as_str()?)?;
    if !public(item) {
        return None;
    }
    let cover = item["image"]["url"].as_str().filter(|url| {
        url.starts_with(&format!("{}/", Seasons::BASE))
            && url.len() <= 2048
            && !url.contains(['?', '#', '@', '\\'])
            && !url.contains(char::is_whitespace)
    });
    Some(BookItem {
        key: format!("{}/seasons/{part}", Seasons::BASE),
        title: title.into(),
        author: None,
        cover_url: cover.map(str::to_owned),
    })
}

fn count(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| {
        let digits = value.as_str()?.trim();
        digits
            .bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| digits.parse().ok())
            .flatten()
    })
}

fn catalog(query: &str, page: u32, offset: Option<u32>) -> Result<BookPage> {
    let payload = parse(&get(&format!("{}/api/seasons?{query}", Seasons::BASE))?)?;
    let rows = payload["data"]
        .as_array()
        .filter(|v| v.len() <= 100)
        .ok_or(Fail::InvalidResponse)?;
    let mut sort: Vec<_> = rows.iter().collect();
    sort.sort_by_key(|r| number(r));
    let mut seen = BTreeSet::new();
    let books = sort
        .into_iter()
        .filter_map(card)
        .filter(|r| seen.insert(r.key.clone()))
        .collect();
    let pages = &payload["meta"]["pagination"];
    let more = match offset {
        Some(start) => count(&pages["total"])
            .is_some_and(|total| u64::from(start) + (rows.len() as u64) < total),
        None => count(&pages["pageCount"]).is_some_and(|count| u64::from(page) < count),
    };
    Ok(BookPage {
        books,
        has_next_page: more && !rows.is_empty(),
    })
}

fn published(path: &str) -> Result<&str> {
    path.strip_prefix("seasons/")
        .and_then(slug)
        .ok_or(Fail::Permission)
}

fn info(id: &str) -> Result<Value> {
    let api = format!(
        "{}/api/seasons?filters[slug][$eq]={id}&populate=*",
        Seasons::BASE
    );
    let mut result = parse(&get(&api)?)?;
    let data = result["data"].as_array_mut().ok_or(Fail::InvalidResponse)?;
    if data.len() != 1 || data[0]["slug"].as_str() != Some(id) {
        return Err(Fail::Stale);
    }
    let row = data.pop().ok_or(Fail::Unavailable)?;
    if card(&row).is_none() {
        return Err(Fail::Unavailable);
    }
    Ok(row)
}

fn episodes(series: &Value) -> Result<BTreeMap<u32, (&str, &str)>> {
    let rows = series["episodes"]
        .as_array()
        .filter(|r| r.len() <= 512)
        .ok_or(Fail::Unavailable)?;
    let mut out = BTreeMap::new();
    let mut ids = BTreeSet::new();
    for item in rows.iter().filter(|i| public(i)) {
        let (Some(n), Some(id), Some(title)) = (
            number(item),
            item["slug"].as_str().and_then(slug),
            match &item["name"] {
                Value::Null => Some(""),
                Value::String(s) if s.trim().is_empty() => Some(""),
                v => v.as_str().and_then(name),
            },
        ) else {
            continue;
        };
        if out.get(&n) == Some(&(id, title)) {
            continue;
        }
        if !ids.insert(id) || out.insert(n, (id, title)).is_some() {
            return Err(Fail::Stale);
        }
    }
    Ok(out)
}

fn parse_selection(key: &str) -> Result<(&str, u32, u32, &str)> {
    let (series, rest) = key
        .strip_prefix("builtin.onepacetr.anime.")
        .and_then(|s| s.split_once('.'))
        .ok_or(Fail::Permission)?;
    let (s, part) = rest.split_once('.').ok_or(Fail::Permission)?;
    let series_no = s
        .parse::<u32>()
        .ok()
        .filter(|v| (1..=999999).contains(v) && s == v.to_string())
        .ok_or(Fail::Permission)?;
    let (n, ep) = part.split_once('.').ok_or(Fail::Permission)?;
    let index = n
        .parse::<u32>()
        .ok()
        .filter(|v| (1..=999999).contains(v) && n == v.to_string())
        .ok_or(Fail::Permission)?;
    Ok((
        slug(series).ok_or(Fail::Permission)?,
        series_no,
        index,
        slug(ep).ok_or(Fail::Permission)?,
    ))
}

fn players(episode: &Value, id: &str, n: u32) -> Result<Vec<Track>> {
    if !public(episode) {
        return Err(Fail::Unavailable);
    }
    if !episode["slug"].is_null() && episode["slug"].as_str() != Some(id)
        || !episode["number"].is_null() && number(episode) != Some(n)
    {
        return Err(Fail::Stale);
    }
    let end = expiry(episode).ok_or(Fail::InvalidResponse)?;
    let rows = episode["players"]
        .as_array()
        .filter(|v| v.len() <= 64)
        .ok_or(Fail::Unavailable)?;
    let mut out = Players::default();
    for row in rows.iter().filter(|v| public(v)) {
        let Some(url) = row["url"].as_str() else {
            continue;
        };
        let source = row["name"].as_str().unwrap_or_default().trim();
        if ["gettsu", "vidguard"]
            .iter()
            .any(|s| source.eq_ignore_ascii_case(s))
            || [
                "abyssplayer",
                "short.icu",
                "short.ink",
                "gett.su",
                "listeamed.net",
                "upns.live",
                "drive.google.com",
            ]
            .iter()
            .any(|host| url.contains(host))
        {
            continue;
        }
        let Some(until) = expiry(row) else { continue };
        out.push(
            url,
            source,
            Edition::anime(),
            until.into_iter().chain(end).min(),
        );
    }
    Ok(out.into_tracks())
}

impl Site for Seasons {
    const ID: &'static str = "org.omnira.tr.onepacetr";
    const NAME: &'static str = "One Pace TR";
    const LANG: &'static str = "tr";
    const BASE: &'static str = "https://onepacetradmin-v3-4f0db9f5d700.herokuapp.com";
    const INFO: &'static str = "Sezon ve bölüm araması, seçilen bölümün herkese açık oynatıcıları.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[("seasons", "Sezonlar")];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        if section != "seasons" {
            return Err(Fail::Unsupported);
        }
        catalog(
            &format!("pagination[page]={page}&pagination[pageSize]=100&{FIELDS}"),
            page,
            None,
        )
    }

    fn search(q: &str, page: u32) -> Result<BookPage> {
        let start = (page - 1) * 30;
        let query = encode_query_component(q);
        let filters = format!(
            "filters[$or][0][name][$containsi]={query}&filters[$or][1][episodes][name][$containsi]={query}"
        );
        catalog(
            &format!(
                "sort[0]=number:asc&pagination[start]={start}&pagination[limit]=30&{FIELDS}&{filters}"
            ),
            page,
            Some(start),
        )
    }

    fn kind(key: &str) -> Result<&'static str> {
        published(key).map(|_| "anime")
    }

    fn details(path: &str) -> Result<BookDetails> {
        let item = info(published(path)?)?;
        let book = card(&item).ok_or(Fail::Unavailable)?;
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            cover_url: book.cover_url,
            description: item["content"]
                .as_str()
                .filter(|v| v.len() <= 8192)
                .map(str::to_owned),
            genres: item["resolution"]
                .as_str()
                .and_then(name)
                .filter(|v| v.len() <= 96)
                .map(str::to_owned)
                .into_iter()
                .collect(),
            status: None,
            author: None,
        })
    }

    fn episodes(req: &Request) -> Result<Page> {
        let slug = published(&req.work_key)?;
        let data = info(slug)?;
        let n = number(&data).ok_or(Fail::Unavailable)?;
        let group = season(&format!("s{n}"), &format!("{n}. Sezon"), Some(n));
        let edition = Edition::anime();
        let mut result: Page = edition.work(&req.work_key, Self::NAME, vec![]).into();
        result.work.metadata.insert(
            "omnira.playback.provider.onepacetr".into(),
            MetadataValue {
                version: 1,
                values: BTreeMap::from([("origin".into(), Self::BASE.into())]),
            },
        );
        let mut after = req.cursor.as_deref();
        for (ep, (id, title)) in episodes(&data)? {
            let fallback;
            let title = if title.is_empty() {
                fallback = format!("Bölüm {ep}");
                &fallback
            } else {
                title
            };
            let tag = format!("e{ep}.{id}");
            if let Some(cursor) = after {
                if cursor == tag {
                    after = None;
                }
                continue;
            }
            if result.work.parts.len() == 128 {
                result.next_cursor = result.work.parts.last().map(|p| p.key.clone());
                break;
            }
            let handle = format!("builtin.onepacetr.anime.{slug}.{n}.{ep}.{id}");
            let track = Track::playback_server("onepacetr", "video", Self::NAME, &handle)?;
            let segment = edition.segment("main", vec![track]);
            result.work.parts.push(edition.part_in(
                &group,
                &tag,
                title,
                Some(&ep.to_string()),
                vec![segment],
            ));
        }
        if after.is_some() || req.cursor.is_some() && result.work.parts.is_empty() {
            return Err(Fail::Stale);
        }
        if result.work.parts.is_empty() {
            return Err(Fail::Unavailable);
        }
        result.work.collections.push(group);
        Ok(result)
    }

    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page> {
        if provider != "onepacetr" || req.playback_links()? != Some(handle) || req.cursor.is_some()
        {
            return Err(Fail::Permission);
        }
        let (series, series_no, n, ep) = parse_selection(handle)?;
        let season = info(series)?;
        if number(&season) != Some(series_no)
            || episodes(&season)?.get(&n).is_none_or(|item| item.0 != ep)
        {
            return Err(Fail::Stale);
        }
        let row = parse(&get(&format!("{}/api/episodes/{ep}", Self::BASE))?)?;
        routing::selected(
            req,
            Edition::anime(),
            Self::NAME,
            players(&row["data"], ep, n)?,
        )
    }
}

omnira_source_sdk::export_extended_source!(Guest<Seasons, 5>);

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ambiguous_or_renumbered_data_is_not_substituted() {
        let series = json!({"episodes":[{"number":1,"slug":"pilot","name":"A"},
            {"number":2,"slug":"pilot","name":"B"}]});
        assert!(matches!(episodes(&series), Err(Fail::Stale)));
        for selection in [
            "builtin.onepacetr.anime.river.1.01.pilot",
            "builtin.onepacetr.anime.river.1.1.pilot.other",
        ] {
            assert!(parse_selection(selection).is_err());
        }
        assert!(matches!(
            players(&json!({"slug":"new"}), "old", 1),
            Err(Fail::Stale)
        ));
    }
}

#[cfg(test)]
mod pagination_tests {
    use super::*;
    #[test]
    fn count_fields_accept_only_whole_nonnegative_numbers() {
        for invalid in ["-1", "1.5", "+4", ""] {
            assert_eq!(count(&Value::from(invalid)), None);
        }
        assert_eq!(count(&Value::from(" 12 ")), Some(12));
    }
}
