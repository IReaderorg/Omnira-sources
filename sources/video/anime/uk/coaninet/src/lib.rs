// SPDX-License-Identifier: GPL-3.0-only
//! CoaninetProvider v3. Page through the site's own season tabs. Only a fresh
//! public episode response can nominate audio variants to the reviewed player.
use europe_video::{Fail, Result, decode, format_from_url, get, https, text, video};
use omnira_regional_video::{Guest, Site, web};
use omnira_source_sdk::{
    content::{MetadataValue, Page, Request, Track},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
    templates::{
        media::{self, Edition},
        playback::{Links, load_links},
    },
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hasher};

const SITE: &str = "https://coani.net";
const API: &str = "https://coani.net/api/public/film";
struct Coani;
type CoaniGuest = Guest<Coani, 5>;
omnira_source_sdk::export_extended_source!(CoaniGuest);

fn slug(s: &str) -> bool {
    (1..=132).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        && !s
            .split('-')
            .any(|p| matches!(p, "adult" | "hentai" | "nsfw"))
}

fn route(path: &str) -> Option<(&str, &str)> {
    let (parent, season) = path.strip_prefix("catalog/")?.split_once('/')?;
    (slug(parent) && slug(season) && path.len() <= 230).then_some((parent, season))
}

fn local(link: &str) -> Option<&str> {
    let path = link.strip_prefix(SITE).unwrap_or(link).strip_prefix('/')?;
    let path = path.strip_suffix('/').unwrap_or(path);
    route(path)?;
    Some(path)
}

fn allow(item: &Value) -> bool {
    item.is_object()
        && [
            "locked",
            "adult",
            "restricted",
            "premium",
            "requiresLogin",
            "drm",
            "headers",
            "protected",
            "expired",
            "private",
            "license",
            "encrypted",
        ]
        .iter()
        .all(|f| item[*f].is_null() || item[*f] == false)
        && item.get("available").is_none_or(|v| v == true)
}

fn poster(url: &str) -> Option<String> {
    (url.starts_with("https://coani.net/") && !url.contains('?') && https(url).is_some())
        .then(|| url.to_owned())
}

fn card(path: &str, title: &str, art: Option<&str>) -> Option<BookItem> {
    route(path)?;
    Some(BookItem {
        key: format!("{SITE}/{path}"),
        title: text(title, 256)?.into(),
        author: None,
        cover_url: art.and_then(poster),
    })
}

fn search_page(term: &str, books: &mut BTreeMap<String, BookItem>) -> Result<()> {
    let q = encode_query_component(term).replace("%20", "+");
    let data: Value = decode(&get(&format!("{API}/catalog?search={q}"))?)?;
    if !allow(&data) {
        return Err(Fail::Permission);
    }
    for item in data["data"]
        .as_array()
        .ok_or(Fail::InvalidResponse)?
        .iter()
        .take(128)
    {
        let row = &item["data"];
        if !allow(item) || !allow(row) {
            continue;
        }
        let (Some(show), Some(season), Some(name)) = (
            row["film_seo_slug"].as_str(),
            row["seo_slug"].as_str(),
            row["name"].as_str(),
        ) else {
            continue;
        };
        let path = format!("catalog/{show}/{season}");
        if let Some(item) = card(&path, name, row["preview"]["preview_main"].as_str()) {
            books.entry(path).or_insert(item);
        }
    }
    Ok(())
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn tabs<'a>(rows: &'a [web::Row], parent: &str) -> Result<Vec<&'a str>> {
    let mut visited = BTreeSet::new();
    let mut pages = Vec::new();
    for row in rows {
        let Some((show, season)) = web::field(row, 0).and_then(local).and_then(route) else {
            continue;
        };
        if show == parent && visited.insert(season) {
            pages.push(season);
        }
    }
    if !rows.is_empty() && pages.is_empty() {
        return Err(Fail::Stale);
    }
    Ok(pages)
}

fn positive(raw: &str) -> Option<u32> {
    raw.parse::<u32>()
        .ok()
        .filter(|n| *n > 0 && n.to_string() == raw)
}

fn number(raw: &Value) -> Option<u32> {
    if let Some(value) = raw.as_str() {
        return positive(value);
    }
    u32::try_from(raw.as_u64()?).ok().filter(|n| *n > 0)
}

struct Season {
    film: u32,
    id: u32,
    number: Option<u32>,
}

fn lookup(slug: &str) -> Result<Season> {
    let body: Value = decode(&get(&format!("{API}/season?slug={slug}"))?)?;
    let data = &body["data"];
    if !allow(&body) || !allow(data) || !allow(&data["film"]) {
        return Err(Fail::Permission);
    }
    if data
        .get("seo_slug")
        .is_some_and(|v| v.as_str() != Some(slug))
    {
        return Err(Fail::Stale);
    }
    Ok(Season {
        film: number(&data["film"]["id"]).ok_or(Fail::InvalidResponse)?,
        id: number(&data["id"]).ok_or(Fail::InvalidResponse)?,
        number: number(&data["season_number"]).filter(|n| *n <= 999_999),
    })
}

fn episodes(season: u32) -> Result<Value> {
    let body: Value = decode(&get(&format!("{API}/season/{season}/series"))?)?;
    if !allow(&body) {
        return Err(Fail::Permission);
    }
    if body["data"].as_array().is_none_or(|v| v.len() > 4096) {
        return Err(Fail::InvalidResponse);
    }
    Ok(body)
}

fn group(data: &Value, id: u32) -> Result<BTreeMap<u32, Vec<&Value>>> {
    let mut rows: BTreeMap<u32, Vec<&Value>> = BTreeMap::new();
    let mut denied = BTreeSet::new();
    for wrapper in data["data"].as_array().ok_or(Fail::InvalidResponse)? {
        let row = &wrapper["data"];
        if !row["season"]["id"].is_null() && number(&row["season"]["id"]) != Some(id) {
            return Err(Fail::Stale);
        }
        let Some(n) = number(&row["number"]).filter(|n| *n <= 999_999) else {
            continue;
        };
        let voices = rows.entry(n).or_default();
        if allow(wrapper)
            && allow(row)
            && (row["season"].is_null() || allow(&row["season"]))
            && stream(row).is_some()
        {
            voices.push(row);
        } else if let Some(url) = stream(row) {
            denied.insert((n, url));
        }
    }
    for (&n, voices) in &mut rows {
        voices.retain(|row| stream(row).is_some_and(|url| !denied.contains(&(n, url))));
    }
    Ok(rows)
}

fn stream(row: &Value) -> Option<&str> {
    let url = https(row["video"].as_str()?)?;
    (format_from_url(url) == Some("hls")).then_some(url)
}

fn dubs(rows: &[&Value], links: &mut Links) -> Result<()> {
    let mut count = 0;
    for row in rows {
        let Some(url) = stream(row) else { continue };
        let name = row["voice_type"]
            .as_str()
            .and_then(|n| text(n, 64))
            .filter(|n| {
                n.chars()
                    .all(|c| c.is_alphanumeric() || " -()._".contains(c))
            })
            .unwrap_or(Coani::NAME);
        let mut key = DefaultHasher::new();
        key.write(name.as_bytes());
        key.write_u8(0);
        key.write(url.split('?').next().unwrap_or_default().as_bytes());
        let mut track = video(&format!("voice-{:016x}", key.finish()), name, url, "hls")?;
        track.language = Some("uk".into());
        track.edition = Some(name.into());
        if links.add(track)? {
            count += 1;
            if count == 32 {
                break;
            }
        }
    }
    if count == 0 {
        Err(Fail::Unavailable)
    } else {
        Ok(())
    }
}

fn index(req: &Request) -> Result<Page> {
    let (parent, current) = route(&req.work_key).ok_or(Fail::Permission)?;
    let html = get(&format!("{SITE}/{}", req.work_key))?;
    let rows = web::rows(
        &html,
        ".seasons-tabs a.seasons-tab[href]",
        &[("", "href")],
        128,
    )?;
    let mut seasons = tabs(&rows, parent)?;
    if seasons.is_empty() {
        seasons.push(current);
    } else if !seasons.contains(&current) {
        return Err(Fail::Stale);
    }
    // Start with the exact selected season, then offer its other linked seasons.
    let first = seasons
        .iter()
        .position(|s| *s == current)
        .ok_or(Fail::Stale)?;
    seasons.rotate_left(first);
    let (pos, expected, expected_season, after) = if let Some(cursor) = req.cursor.as_deref() {
        let mut fields = cursor.split('.');
        let show = fields.next().and_then(positive).ok_or(Fail::Stale)?;
        let slot = fields.next().ok_or(Fail::Stale)?;
        let parent_id = fields
            .next()
            .and_then(|v| v.parse::<u32>().ok())
            .ok_or(Fail::Stale)?;
        let last = fields
            .next()
            .and_then(|v| v.parse::<u32>().ok())
            .ok_or(Fail::Stale)?;
        let i = seasons.iter().position(|s| *s == slot).ok_or(Fail::Stale)?;
        if fields.next().is_some() {
            return Err(Fail::Stale);
        }
        (i, Some(show), parent_id, last)
    } else {
        (0, None, 0, 0)
    };
    let slug = seasons[pos];
    let season = lookup(slug)?;
    if expected.is_some_and(|wanted| wanted != season.film)
        || (after != 0 && expected_season != season.id)
    {
        return Err(Fail::Stale);
    }
    let body = episodes(season.id)?;
    let grouped = group(&body, season.id)?;
    if after > 0 && !grouped.contains_key(&after) {
        return Err(Fail::Stale);
    }
    let edition = Edition::anime();
    let mut work = edition.work(&req.work_key, Coani::NAME, vec![]);
    let collection = media::season(
        &format!("season-{}", season.id),
        &season
            .number
            .map_or_else(|| slug.to_owned(), |n| format!("Сезон {n}")),
        season.number,
    );
    let mut more = None;
    let mut last = after;
    for (n, voices) in grouped {
        if n <= after || voices.is_empty() {
            continue;
        }
        if work.parts.len() == 128 {
            more = Some(format!("{}.{slug}.{}.{last}", season.film, season.id));
            break;
        }
        let mut track = Track::playback_server(
            "coaninet",
            "video",
            Coani::NAME,
            &format!("builtin.coaninet.{slug}.{}.{}.{n}", season.film, season.id),
        )?;
        track.seekable = true;
        work.parts.push(edition.part_in(
            &collection,
            &format!("ep-{}-{n}", season.id),
            &format!("Серія {n}"),
            Some(&n.to_string()),
            vec![edition.segment("video", vec![track])],
        ));
        last = n;
    }
    if work.parts.is_empty() {
        return Err(Fail::Unavailable);
    }
    work.collections.push(collection);
    work.metadata.insert(
        "omnira.playback.provider.coaninet".into(),
        MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), SITE.into())]),
        },
    );
    let next_cursor = more.or_else(|| {
        seasons
            .get(pos + 1)
            .map(|s| format!("{}.{s}.0.0", season.film))
    });
    Ok(Page { work, next_cursor })
}

impl Site for Coani {
    const ID: &'static str = "org.omnira.uk.coaninet";
    const NAME: &'static str = "Coaninet";
    const LANG: &'static str = "uk";
    const BASE: &'static str = SITE;
    const INFO: &'static str =
        "Аніме та дунхуа українською. Вибирайте сезон, серію й доступне озвучення.";
    const LISTS: &'static [(&'static str, &'static str)] = &[("home", "Аніме")];
    const HTML: bool = true;

    fn list(_: &str, page: u32) -> Result<BookPage> {
        let body = get(&format!("{SITE}/?page={page}"))?;
        let rows = web::rows(
            &body,
            "div.data-listing div.film-card-v2",
            &[
                ("div.film-card-v2__info > a", "href"),
                ("div.film-card-v2__info > a", ""),
                ("a > img", "src"),
            ],
            128,
        )?;
        let mut seen = BTreeSet::new();
        let books: Vec<_> = rows
            .iter()
            .filter_map(|row| {
                let path = local(web::field(row, 0)?)?;
                let card = card(path, web::field(row, 1)?, web::field(row, 2))?;
                seen.insert(path).then_some(card)
            })
            .collect();
        Ok(BookPage {
            has_next_page: !books.is_empty() && page < 1000 && {
                let target = format!("/?page={}", page + 1);
                web::rows(&body, "a[href*='?page=']", &[("", "href")], 128)?
                    .iter()
                    .filter_map(|r| web::field(r, 0))
                    .any(|href| {
                        let href = href.strip_prefix(SITE).unwrap_or(href);
                        href == target || href == &target[1..]
                    })
            },
            books,
        })
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let mut items = BTreeMap::new();
        search_page(query, &mut items)?;
        let first = capitalize(query);
        if first != query {
            search_page(&first, &mut items)?;
        }
        if items.is_empty() {
            let title = query
                .split_whitespace()
                .map(capitalize)
                .collect::<Vec<_>>()
                .join(" ");
            if title != first && title != query {
                search_page(&title, &mut items)?;
            }
        }
        Ok(BookPage {
            books: items.into_values().take(128).collect(),
            has_next_page: false,
        })
    }

    fn details(path: &str) -> Result<BookDetails> {
        let html = get(&format!("{SITE}/{path}"))?;
        let rows = web::rows(
            &html,
            "html",
            &[
                (".film-info__preview img", "alt"),
                ("div.film-info__description", ""),
                ("div.film-info__preview > img", "src"),
            ],
            1,
        )?;
        let row = rows.first().ok_or(Fail::InvalidResponse)?;
        let item = card(
            path,
            web::field(row, 0).ok_or(Fail::InvalidResponse)?,
            web::field(row, 2),
        )
        .ok_or(Fail::InvalidResponse)?;
        let tags = web::rows(&html, ".film-info__row_value_links > a", &[("", "")], 32)?;
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: None,
            cover_url: item.cover_url,
            description: web::field(row, 1)
                .and_then(|s| text(s, 16384))
                .map(str::to_owned),
            status: None,
            genres: tags
                .iter()
                .filter_map(|r| text(web::field(r, 0)?, 96).map(str::to_owned))
                .collect(),
        })
    }

    fn kind(path: &str) -> Result<&'static str> {
        route(path).ok_or(Fail::Permission)?;
        Ok("anime")
    }

    fn episodes(req: &Request) -> Result<Page> {
        index(req)
    }

    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page> {
        let mut fields = handle
            .strip_prefix("builtin.coaninet.")
            .ok_or(Fail::Permission)?
            .split('.');
        let slug = fields.next().filter(|v| slug(v)).ok_or(Fail::Permission)?;
        let film = fields.next().and_then(positive).ok_or(Fail::Permission)?;
        let season = fields.next().and_then(positive).ok_or(Fail::Permission)?;
        let ep = fields
            .next()
            .and_then(positive)
            .filter(|e| *e <= 999_999)
            .ok_or(Fail::Permission)?;
        if provider != "coaninet" || fields.next().is_some() {
            return Err(Fail::Permission);
        }
        load_links(req, Edition::anime(), Self::NAME, |_, _, links| {
            let row = lookup(slug)?;
            if (row.film, row.id) != (film, season) {
                return Err(Fail::Stale);
            }
            let body = episodes(season)?;
            let grouped = group(&body, season)?;
            dubs(grouped.get(&ep).ok_or(Fail::Stale)?, links)?;
            Ok(None)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn another_show_or_lookalike_origin_cannot_select_a_season() {
        let rows = [
            "/catalog/a/first",
            "/catalog/b/second",
            "https://coani.net.example.org/catalog/a/other",
            "https://coani.net/catalog/a/final/",
            "/catalog/a/first",
            "/catalog/a/slug?target=other",
        ]
        .map(|s| vec![Some(s.to_owned())]);
        assert_eq!(
            tabs(&rows, "a").expect("find the two distinct season tabs for show a"),
            ["first", "final"]
        );
        assert!(tabs(&rows, "unrelated").is_err());
        assert!(positive("001").is_none());
    }

    #[test]
    fn voices_are_grouped_by_the_exact_coordinate() {
        let body = json!({"data":[
            {"data":{"number":3,"season":{"id":1},"voice_type":"A","video":"https://cdn.example.org/main.m3u8"}},
            {"data":{"number":3,"season":{"id":1},"voice_type":"B","video":"https://cdn.example.org/b.m3u8"}},
            {"data":{"number":4,"premium":true,"video":"https://cdn.example.org/locked.m3u8"}},
            {"data":{"number":2,"video":"https://cdn.example.org/embed"}}
        ]});
        let rows = group(&body, 1).expect("group the voices for season one");
        assert_eq!(rows[&3].len(), 2);
        assert!(rows[&4].is_empty());
        assert!(rows[&2].is_empty());
        assert!(matches!(group(&body, 2), Err(Fail::Stale)));
        let mut links = Links::default();
        dubs(&rows[&3], &mut links).expect("collect the public voices for episode three");
        let tracks = links
            .segment(Edition::anime(), "test")
            .expect("build the episode segment with both voice tracks")
            .tracks;
        assert_eq!(tracks.len(), 2);
        assert!(tracks.iter().all(|t| !t.download && !t.cast && t.adaptive));
    }
}
