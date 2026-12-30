// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Channel, Provider, api};
use omnira_regional_video::{
    Guest,
    episode::number,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::collections::{BTreeMap, BTreeSet};

fn index(value: &str) -> Option<u32> {
    let n = number(value)?;
    (n > 0 && n.to_string() == value).then_some(n)
}

fn insert(
    found: &mut BTreeMap<(u32, u32), Episode>,
    season: u32,
    episode: u32,
    url: &str,
    title: Option<&str>,
) -> Result<()> {
    if let Some(first) = found.get(&(season, episode)) {
        return if first.target == url {
            Ok(())
        } else {
            Err(Failure::Stale)
        };
    }
    if found.len() >= 512 {
        return Err(Failure::InvalidResponse);
    }
    found.insert(
        (season, episode),
        Episode {
            target: url.into(),
            title: title
                .and_then(api::name)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("{episode}. Bölüm")),
            number: Some(episode),
            season: Some((season, format!("{season}. Sezon"))),
        },
    );
    Ok(())
}

// Keep /watch/ playback in the same reviewed guest. The catalog below
// resolves a season map; the normal public page reader owns its media.
struct Playback;

impl Provider for Playback {
    const ID: &'static str = Registration::ID;
    const KEY: &'static str = Registration::KEY;
    const BASE: &'static str = Registration::BASE;
    const NAME: &'static str = Registration::NAME;
    const INFO: &'static str = Registration::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Registration::LISTS;
    const PATHS: &'static [&'static str] = &[
        "animeler/",
        "kesfet/",
        "kategoriler/?category=action",
        "kategoriler/?category=komedi",
        "kategoriler/?category=dram",
        "kategoriler/?category=fantasy",
        "kategoriler/?category=scifi__fantasy",
    ];
    const PREFIXES: &'static [(&'static str, &'static str)] = &[("anime/", "anime")];
    const SEARCH: (&'static str, &'static str) = ("search_api.php", "q");
}

fn slug(path: &str) -> Option<&str> {
    api::slug(path.trim_end_matches('/').strip_prefix("anime/")?)
}

fn slot(target: &str) -> Option<(&str, u32, u32)> {
    let (key, pair) = target
        .trim_end_matches('/')
        .strip_prefix("watch/")?
        .split_once("/season/")?;
    let (s, e) = pair.split_once("/episode/")?;
    Some((api::slug(key)?, index(s)?, index(e)?))
}

// The season map may be partial. Restrictions still apply to the same
// numeric episode in the DOM or under a padded key in another group.
fn seasons(
    body: &str,
    id: &str,
    chapters: &mut BTreeMap<(u32, u32), Episode>,
) -> Result<BTreeSet<(u32, u32)>> {
    let mut declarations = body.match_indices("allSezonlar").filter_map(|(i, token)| {
        let prefix = body[..i].trim_end().strip_suffix("var")?;
        if prefix.ends_with(|ch: char| ch.is_ascii_alphanumeric() || ch == '_') {
            return None;
        }
        body[i + token.len()..].trim_start().strip_prefix('=')
    });
    let Some(script_data) = declarations.next() else {
        return Ok(BTreeSet::new());
    };
    if declarations.next().is_some() {
        return Err(Failure::Stale);
    }
    let value = script_data
        .split_once(';')
        .map(|(v, _)| v.trim())
        .filter(|v| v.len() < 256 * 1024)
        .ok_or(Failure::InvalidResponse)?;
    let data = api::parse(value)?;
    let groups = data
        .as_object()
        .filter(|v| v.len() <= 128)
        .ok_or(Failure::InvalidResponse)?;
    let mut blocked = BTreeSet::new();
    for (season, map) in groups {
        let (Some(s), Some(group)) = (number(season), map.as_object()) else {
            continue;
        };
        for (episode, details) in group {
            let Some(e) = number(episode) else { continue };
            if !api::public(details)
                || details["requiresAuth"] == true
                || details["requiresSubscription"] == true
            {
                blocked.insert((s, e));
                continue;
            }
            let href = format!("watch/{id}/season/{s}/episode/{e}");
            insert(chapters, s, e, &href, None)?;
        }
    }
    for key in &blocked {
        chapters.remove(key);
    }
    Ok(blocked)
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.tr.deokwave";
    const KEY: &'static str = "deokwave";
    const BASE: &'static str = "https://deokwave.com";
    const LANG: &'static str = "tr";
    const NAME: &'static str = "Deokwave";
    const INFO: &'static str = "Anime sezonları ve yayınlanan bölüm seçenekleri.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("anime", "Animeler"),
        ("discover", "Keşfet"),
        ("action", "Aksiyon"),
        ("comedy", "Komedi"),
        ("drama", "Dram"),
        ("fantasy", "Fantastik"),
        ("science", "Bilim Kurgu"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let mut page = Playback::list(section, page)?;
        page.books
            .retain(|book| web::path::<Self>(&book.key).and_then(slug).is_some());
        Ok(page)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page > 1 {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/search_api.php", Self::BASE), "q", query)?;
        let value = api::parse(&web::fetch::<Self>(&url)?)?;
        let entries = value["animes"]
            .as_array()
            .filter(|v| v.len() <= 256)
            .ok_or(Failure::InvalidResponse)?;
        let mut found = web::empty();
        let mut seen = std::collections::BTreeSet::new();
        for entry in entries {
            if !api::public(entry) {
                continue;
            }
            let Some(name) = ["name_english", "name"]
                .iter()
                .find_map(|k| entry[*k].as_str().and_then(api::name))
            else {
                continue;
            };
            let Some(raw) = entry["animeid"].as_str().map(str::trim) else {
                continue;
            };
            let Some(key) = api::slug(raw.trim_start_matches('/'))
                .or_else(|| web::path::<Self>(raw).and_then(slug))
            else {
                continue;
            };
            if let Some(item) =
                web::item::<Self>(&format!("anime/{key}/"), name, entry["poster"].as_str())
                && seen.insert(key)
            {
                found.books.push(item);
            }
        }
        Ok(found)
    }

    fn kind(path: &str) -> Result<&'static str> {
        slug(path).map(|_| "anime").ok_or(Failure::Permission)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        Channel::<Playback>::details(path, body)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        Self::details(path, html)?;
        let id = slug(path).ok_or(Failure::Permission)?;
        for rest in html.split("animeIdJs").skip(1) {
            if let Some(data) = rest.trim_start().strip_prefix('=') {
                let value = data
                    .get(..data.len().min(128))
                    .and_then(|raw| raw.split_once(';'))
                    .map(|(v, _)| v.trim())
                    .ok_or(Failure::Stale)?;
                if !["'", "\""]
                    .iter()
                    .any(|quote| value == format!("{quote}{id}{quote}"))
                {
                    return Err(Failure::Stale);
                }
            }
        }
        let mut entries = BTreeMap::new();
        let blocked = seasons(html, id, &mut entries)?;
        for row in rows(html, "a[href*='/watch/']", &[("", "href"), ("", "")], 512)? {
            let Some(href) = field(&row, 0).and_then(web::path::<Self>) else {
                continue;
            };
            if let Some((owner, s, e)) = slot(href)
                && owner == id
                && !blocked.contains(&(s, e))
            {
                insert(
                    &mut entries,
                    s,
                    e,
                    href.trim_end_matches('/'),
                    field(&row, 1),
                )?;
            }
        }
        Ok(entries.into_values().collect())
    }

    fn playable(path: &str) -> bool {
        slot(path).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, path: &str) -> Result<Page> {
        if edition.work_kind != "anime" || !Self::playable(path) {
            return Err(Failure::Permission);
        }
        Channel::<Playback>::selection(req, edition, &format!("ep/{path}"))
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 5>);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authoritative_seasons_exclude_locked_slots() {
        let mut map = BTreeMap::new();
        let blocked = seasons(
            r#"var   allSezonlar = {"02":{"3":{},"4":{"locked":true}},"2":{"4":{}}};"#,
            "nehir",
            &mut map,
        )
        .expect("literal map");
        assert!(blocked.contains(&(2, 4)));
        assert_eq!(map.len(), 1);
        assert_eq!(map[&(2, 3)].target, "watch/nehir/season/2/episode/3");
        assert!(slot("watch/nehir/season/02/episode/3").is_none());
    }
}
