// SPDX-License-Identifier: GPL-3.0-or-later
//! ARTE's anonymous web EMAC v4 and Player v2 interfaces. Locale controls
//! program discovery as well as the requested player configuration.
use europe_video::{
    BroadcastFiles, Fail, Programme, Result, Service, decode, https, identifier, text,
};
use omnira_source_sdk::{
    protocol::{BookDetails, BookItem, BookPage},
    templates::{media::Edition, playback::Links},
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    marker::PhantomData,
};

mod versions;

const API: &str = "https://api.arte.tv";
const WEB: &str = "https://www.arte.tv";
const IMAGE: &str = "https://api-cdn.arte.tv/";

pub trait Language {
    const CODE: &'static str;
    const ID: &'static str;
    const DESCRIPTION: &'static str;
    const SECTIONS: &'static [(&'static str, &'static str)];
}

pub struct Arte<L>(PhantomData<L>);

fn web(lang: &str) -> String {
    format!("{API}/api/emac/v4/{lang}/web")
}

fn program<'a>(lang: &str, url: &'a str) -> Option<&'a str> {
    let path = url.strip_prefix(WEB).unwrap_or(url).strip_prefix('/')?;
    let id = path
        .strip_prefix(lang)?
        .strip_prefix("/videos/")?
        .split('/')
        .next()?;
    (identifier(id) && id.len() <= 80 && !id.contains('.')).then_some(id)
}

fn path_id<'a>(lang: &str, path: &'a str) -> Result<&'a str> {
    let id = path
        .strip_prefix(lang)
        .and_then(|s| s.strip_prefix("/videos/"))
        .and_then(|s| s.strip_suffix('/'))
        .ok_or(Fail::Permission)?;
    if !identifier(id) || id.len() > 80 || id.contains('.') {
        return Err(Fail::Permission);
    }
    Ok(id)
}

fn picture(img: Option<&Image>) -> Option<String> {
    let url = img?.url.as_deref()?.replace("__SIZE__", "380x214");
    (url.starts_with(IMAGE) && !url.contains('?') && https(&url).is_some()).then_some(url)
}

#[derive(Deserialize)]
struct Image {
    url: Option<String>,
}
#[derive(Deserialize)]
struct Kind {
    code: Option<String>,
}
#[derive(Deserialize)]
struct Availability {
    #[serde(rename = "hasVideoStreams")]
    available: Option<bool>,
    start: Option<String>,
    end: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    genre: Option<Genre>,
    kind: Option<Kind>,
    program_id: Option<String>,
    url: Option<String>,
    title: Option<String>,
    subtitle: Option<String>,
    main_image: Option<Image>,
    availability: Option<Availability>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Genre {
    label: Option<String>,
    genre_name: Option<String>,
}

impl Card {
    fn selected(&self, lang: &str) -> Option<(&str, &str)> {
        if self.kind.as_ref().and_then(|k| k.code.as_deref()) == Some("TOPIC") {
            return None;
        }
        let id = program(lang, self.url.as_deref()?)?;
        if !id.starts_with("RC")
            && (self.availability.as_ref().and_then(|a| a.available) == Some(false)
                || self
                    .program_id
                    .as_deref()
                    .is_some_and(|s| !s.is_empty() && s != id))
        {
            return None;
        }
        Some((id, text(self.title.as_deref()?, 256)?))
    }
}

#[derive(Deserialize)]
struct Pagination {
    page: u32,
    pages: u32,
}
#[derive(Deserialize)]
struct Content {
    data: Vec<Card>,
    pagination: Option<Pagination>,
}
#[derive(Deserialize)]
struct Display {
    template: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Zone {
    id: Option<String>,
    slug: Option<String>,
    content: Option<Content>,
    display_options: Option<Display>,
}
#[derive(Deserialize)]
struct Overview {
    zones: Vec<Zone>,
}

fn apply_dates(
    content: &mut Content,
    clock: europe_video::publication::ResponseTime,
) -> Result<()> {
    let mut windows = Vec::new();
    for card in &content.data {
        if let Some(a) = &card.availability {
            windows.push((a.start.as_deref(), a.end.as_deref()));
        }
    }
    let allowed = clock.windows(&windows)?;
    for (availability, ok) in content
        .data
        .iter_mut()
        .filter_map(|card| card.availability.as_mut())
        .zip(allowed)
    {
        if !ok {
            availability.available = Some(false);
        }
    }
    Ok(())
}

fn feed(
    lang: &str,
    body: &str,
    search_page: Option<u32>,
    clock: europe_video::publication::ResponseTime,
) -> Result<BookPage> {
    let mut data: Overview = decode(body)?;
    let mut more = false;
    let mut seen = BTreeSet::new();
    let mut books = Vec::new();
    for content in data.zones.iter_mut().filter_map(|z| z.content.as_mut()) {
        apply_dates(content, clock)?;
        if let (Some(page), Some(paging)) = (search_page, content.pagination.as_ref()) {
            if paging.page != page && !content.data.is_empty() {
                return Err(Fail::Stale);
            }
            more |= paging.page < paging.pages && page < 1000;
        }
        for card in &content.data {
            let Some((id, title)) = card.selected(lang) else {
                continue;
            };
            if books.len() == 128 || !seen.insert(id) {
                continue;
            }
            books.push(BookItem {
                key: format!("{WEB}/{lang}/videos/{id}/"),
                title: title.into(),
                cover_url: picture(card.main_image.as_ref()),
                author: None,
            });
        }
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

#[derive(Deserialize)]
struct OpenGraph {
    image: Option<Image>,
}
#[derive(Deserialize)]
struct Metadata {
    title: String,
    description: Option<String>,
    og: Option<OpenGraph>,
}
#[derive(Deserialize)]
struct Collection {
    code: String,
    language: Option<String>,
    metadata: Metadata,
    zones: Vec<Zone>,
}

fn matches_locale(value: Option<&str>, lang: &str) -> bool {
    value.is_none_or(|code| {
        code.split(['-', '_'])
            .next()
            .is_some_and(|part| part.eq_ignore_ascii_case(lang))
    })
}

fn genres(data: &Collection, lang: &str) -> Vec<String> {
    let mut unique = BTreeSet::new();
    data.zones
        .iter()
        .filter(|zone| {
            zone.display_options
                .as_ref()
                .and_then(|d| d.template.as_deref())
                != Some("single-collectionContent")
        })
        .filter_map(|zone| zone.content.as_ref())
        .flat_map(|content| &content.data)
        .filter_map(|card| {
            let (id, _) = card.selected(lang)?;
            if id.starts_with("RC") {
                return None;
            }
            let genre = card.genre.as_ref()?;
            [genre.label.as_deref(), genre.genre_name.as_deref()]
                .into_iter()
                .flatten()
                .find_map(|s| text(s, 96))
        })
        .filter(|name| unique.insert(*name))
        .take(32)
        .map(str::to_owned)
        .collect()
}

fn collection(lang: &str, id: &str) -> Result<Collection> {
    let (body, clock) = europe_video::get_timed(&format!("{}/collections/{id}", web(lang)))?;
    let mut data: Collection = decode(&body)?;
    for content in data
        .zones
        .iter_mut()
        .filter_map(|zone| zone.content.as_mut())
    {
        apply_dates(content, clock)?;
    }
    if data.code != id || !matches_locale(data.language.as_deref(), lang) {
        return Err(Fail::Stale);
    }
    Ok(data)
}

fn next_url(lang: &str, zone: &str, id: &str, page: u32) -> Result<String> {
    let mut fields = zone.split('_');
    let resource = fields
        .next()
        .filter(|s| identifier(s))
        .ok_or(Fail::InvalidResponse)?;
    if fields.next().is_some_and(|s| s != id) {
        return Err(Fail::Stale);
    }
    let mut url = format!(
        "{}/zones/{resource}/content?page={page}&collectionId={id}",
        web(lang)
    );
    if let Some(sub) = fields.next() {
        if !identifier(sub) || fields.next().is_some() {
            return Err(Fail::InvalidResponse);
        }
        url.push_str("&subCollectionId=");
        url.push_str(sub);
    }
    Ok(url)
}

fn number(title: &str) -> Option<u32> {
    let (episode, total) = title
        .strip_suffix(')')?
        .rsplit_once('(')?
        .1
        .split_once('/')?;
    let episode = episode.parse::<u32>().ok()?;
    (episode > 0 && episode <= total.parse::<u32>().ok()?).then_some(episode)
}

fn episodes(
    lang: &str,
    id: &str,
    data: Collection,
    mut fetch: impl FnMut(&str) -> Result<Content>,
) -> Result<Vec<Programme>> {
    if data.code != id || !matches_locale(data.language.as_deref(), lang) {
        return Err(Fail::Stale);
    }
    let mut seen = BTreeMap::new();
    let mut rows = Vec::new();
    // One initial request, then at most seven explicit zone continuations.
    // A failed continuation must never appear to be a complete season.
    let mut remaining = 7_u8;
    for zone in data.zones {
        if zone
            .display_options
            .as_ref()
            .and_then(|o| o.template.as_deref())
            == Some("single-collectionContent")
        {
            continue;
        }
        let Some(mut current) = zone.content else {
            continue;
        };
        let season = zone
            .slug
            .as_deref()
            .and_then(|s| s.rsplit_once('-'))
            .and_then(|(_, n)| n.parse::<u32>().ok())
            .filter(|n| *n > 0);
        let pages = current.pagination.as_ref().map_or(1, |p| p.pages.max(1));
        let mut page = 1;
        loop {
            if current.pagination.as_ref().is_some_and(|p| {
                (p.page != page || p.pages.max(1) != pages)
                    && (pages > 1 || !current.data.is_empty())
            }) {
                return Err(Fail::Stale);
            }
            for card in &current.data {
                let Some((key, title)) = card.selected(lang) else {
                    continue;
                };
                if key.starts_with("RC") {
                    continue;
                }
                let episode = number(title);
                if let Some(&(old_season, old_episode)) = seen.get(key) {
                    if matches!((old_season, season), (Some(a), Some(b)) if a != b)
                        || matches!((old_episode, episode), (Some(a), Some(b)) if a != b)
                    {
                        return Err(Fail::Stale);
                    }
                    continue;
                }
                seen.insert(key.to_owned(), (season, episode));
                if rows.len() >= 1024 {
                    return Err(Fail::InvalidResponse);
                }
                let mut row = Programme::single(key, title);
                row.season = season;
                row.number = episode;
                if let Some(second) = card.subtitle.as_deref().and_then(|s| text(s, 200))
                    && title.len() + second.len() + 5 <= 256
                {
                    row.title.push_str(" – ");
                    row.title.push_str(second);
                }
                rows.push(row);
            }
            if page == pages {
                break;
            }
            remaining = remaining.checked_sub(1).ok_or(Fail::Unavailable)?;
            page += 1;
            let url = next_url(
                lang,
                zone.id.as_deref().ok_or(Fail::InvalidResponse)?,
                id,
                page,
            )?;
            current = fetch(&url)?;
            if current.data.is_empty() {
                return Err(Fail::Stale);
            }
        }
    }
    Ok(rows)
}

fn protected(row: &Value) -> bool {
    [
        "drm",
        "drmProtected",
        "encrypted",
        "protection",
        "licenseUrl",
        "isRestricted",
        "geoBlocked",
        "isTrailer",
        "isPreview",
        "requiresAuth",
        "requestHeaders",
    ]
    .iter()
    .any(|key| !matches!(row[*key], Value::Null | Value::Bool(false)))
}

fn config(lang: &str, id: &str, body: &str) -> Result<Value> {
    let data: Value = decode(body)?;
    let attrs = &data["data"]["attributes"];
    let meta = &attrs["metadata"];
    if meta["providerId"].as_str() != Some(id)
        || !matches_locale(meta["language"].as_str(), lang)
        || meta["link"]["url"]
            .as_str()
            .is_some_and(|url| url.contains("/videos/") && program(lang, url) != Some(id))
    {
        return Err(Fail::Stale);
    }
    if attrs["live"] != false
        || protected(attrs)
        || protected(&attrs["rights"])
        || protected(meta)
        || attrs["availability"]["hasVideoStreams"] == false
    {
        return Err(Fail::Unavailable);
    }
    Ok(data)
}

fn player_id(id: &str) -> bool {
    identifier(id) && !id.starts_with("RC") && !id.contains('.') && id.len() <= 80
}

fn player_window(
    data: &Value,
    clock: europe_video::publication::ResponseTime,
) -> Result<Option<u64>> {
    let rights = &data["data"]["attributes"]["rights"];
    if rights.is_null() {
        return Ok(None);
    }
    if !rights.is_object() {
        return Err(Fail::InvalidResponse);
    }
    let date = |field: &str| match &rights[field] {
        Value::String(raw) => Ok(Some(raw.as_str())),
        Value::Null => Ok(None),
        _ => Err(Fail::InvalidResponse),
    };
    clock.window(date("begin")?, date("end")?)
}

fn load_config(lang: &str, id: &str) -> Result<(Value, Option<u64>)> {
    if !player_id(id) {
        return Err(Fail::Permission);
    }
    let (body, clock) =
        europe_video::get_timed(&format!("{API}/api/player/v2/config/{lang}/{id}"))?;
    let data = config(lang, id, &body)?;
    let end = player_window(&data, clock)?;
    Ok((data, end))
}

fn add_streams(data: &Value, deadline: Option<u64>, links: &mut Links) -> Result<()> {
    let attrs = &data["data"]["attributes"];
    let rows = attrs["streams"].as_array().ok_or(Fail::Unavailable)?;
    let mut files = BroadcastFiles::until(deadline);
    for stream in rows.iter().take(256) {
        if protected(stream) {
            continue;
        }
        let Some(url) = stream["url"].as_str().and_then(https) else {
            continue;
        };
        let protocol = stream["protocol"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let kind = match (protocol.as_str(), europe_video::format_from_url(url)) {
            ("hls", None | Some("hls")) | ("hls_mobile" | "hls_js" | "", Some("hls")) => "hls",
            ("http" | "https" | "mp4" | "progressive" | "", Some("mp4")) => "mp4",
            _ => continue,
        };
        let Some(slot) = stream["slot"].as_u64() else {
            continue;
        };
        let Some(track) = versions::master(stream, slot, kind, url)? else {
            continue;
        };
        let numeric_id = stream["externalId"].as_u64().map(|n| n.to_string());
        let role = stream["mainQuality"]["code"]
            .as_str()
            .and_then(|s| text(s, 48))
            .or_else(|| {
                stream["mainQuality"]["label"]
                    .as_str()
                    .and_then(|s| text(s, 48))
            });
        files.offer_variant(
            track,
            stream["externalId"].as_str().or(numeric_id.as_deref()),
            role,
        );
    }
    files.publish(links)
}

fn display_title(meta: &Value) -> Result<String> {
    let title = meta["title"]
        .as_str()
        .and_then(|s| text(s, 256))
        .ok_or(Fail::InvalidResponse)?;
    if let Some(second) = meta["subtitle"].as_str().and_then(|s| text(s, 200))
        && second != title
        && title.len() + second.len() + 5 <= 256
    {
        return Ok(format!("{title} – {second}"));
    }
    Ok(title.into())
}

impl<L: Language> Service for Arte<L> {
    const VERSION: u32 = 4;
    const ID: &'static str = L::ID;
    const NAME: &'static str = "ARTE";
    const LANGUAGE: &'static str = L::CODE;
    const DESCRIPTION: &'static str = L::DESCRIPTION;
    const SECTIONS: &'static [(&'static str, &'static str)] = L::SECTIONS;
    const ORIGINS: &'static [&'static str] = &[WEB, API];
    const PROVIDER: &'static str = "arte";
    const RESOLVER: &'static str = API;
    const OPTIONAL_FEATURES: &'static [omnira_source_sdk::capabilities::Feature] = &[
        europe_video::publication::TIME_UTILITY,
        europe_video::publication::CATALOG_DATES,
    ];

    fn supports(id: &str, _: bool) -> bool {
        player_id(id)
    }

    fn browse(section: &str, page: u32) -> Result<BookPage> {
        if page != 1 || !L::SECTIONS.iter().any(|(id, _)| *id == section) {
            return Err(Fail::Unsupported);
        }
        let (body, clock) = europe_video::get_timed(&format!("{}/pages/{section}", web(L::CODE)))?;
        feed(L::CODE, &body, None, clock)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        let url = format!("{}/pages/SEARCH/?page={page}&query={query}", web(L::CODE));
        let (body, clock) = europe_video::get_timed(&url)?;
        feed(L::CODE, &body, Some(page), clock)
    }

    fn edition(path: &str) -> Result<Edition<'static>> {
        let id = path_id(L::CODE, path)?;
        Ok(if id.starts_with("RC") {
            Edition::series()
        } else {
            Edition::movie()
        })
    }

    fn details(path: &str) -> Result<BookDetails> {
        let id = path_id(L::CODE, path)?;
        let (title, description, cover_url, genres) = if id.starts_with("RC") {
            let series = collection(L::CODE, id)?;
            let genres = genres(&series, L::CODE);
            let meta = series.metadata;
            let cover = picture(meta.og.as_ref().and_then(|og| og.image.as_ref()));
            (meta.title, meta.description, cover, genres)
        } else {
            let (data, _) = load_config(L::CODE, id)?;
            let meta = &data["data"]["attributes"]["metadata"];
            let cover = meta["images"]
                .as_array()
                .into_iter()
                .flatten()
                .take(16)
                .find_map(|image| {
                    picture(Some(&Image {
                        url: Some(image["url"].as_str()?.into()),
                    }))
                });
            (
                display_title(meta)?,
                meta["description"].as_str().map(str::to_owned),
                cover,
                vec![],
            )
        };
        Ok(BookDetails {
            key: format!("{WEB}/{path}"),
            title: text(&title, 256).ok_or(Fail::InvalidResponse)?.into(),
            description: description.filter(|s| s.len() <= 16_384 && !s.trim().is_empty()),
            cover_url,
            status: None,
            genres,
            author: None,
        })
    }

    fn programmes(path: &str) -> Result<Vec<Programme>> {
        let id = path_id(L::CODE, path)?;
        if id.starts_with("RC") {
            episodes(L::CODE, id, collection(L::CODE, id)?, |url| {
                let (body, clock) = europe_video::get_timed(url)?;
                let mut content = decode(&body)?;
                apply_dates(&mut content, clock)?;
                Ok(content)
            })
        } else {
            let (data, end) = load_config(L::CODE, id)?;
            add_streams(&data, end, &mut Links::default())?;
            let title = display_title(&data["data"]["attributes"]["metadata"])?;
            Ok(vec![Programme::single(id, &title)])
        }
    }

    fn selected(id: &str, _: bool, links: &mut Links) -> Result<()> {
        let (data, end) = load_config(L::CODE, id)?;
        add_streams(&data, end, links)
    }
}

#[cfg(test)]
mod tests;
