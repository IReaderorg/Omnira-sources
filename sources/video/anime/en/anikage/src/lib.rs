// SPDX-License-Identifier: Apache-2.0
//! Independent AniKage JSON client. Only an explicit server selection loads sources.
use omnira_regional_video::{
    Guest, Site, media, players,
    raghav::{self, Result, positive},
    routing,
    web::steps,
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{MetadataValue, Page, Request, Track},
    host::utilities,
    protocol::{BookDetails, BookItem, BookPage, HostHttpRequest},
    templates::media::Edition,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

struct AniKage;
const API: &str = "https://anikage.cc/api/media/anime";
const PROVIDER: &str = "anikage";

fn read(path: &str) -> Result<Value> {
    raghav::json(HostHttpRequest::get(format!("{API}/{path}")))
}
fn field(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|s| {
        !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control) && !s.contains("://")
    })
}
fn component(raw: &str, max: usize) -> bool {
    (1..=max).contains(&raw.len())
        && raw
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
fn slug(path: &str) -> Result<&str> {
    path.strip_prefix("anime/")
        .filter(|s| component(s, 90))
        .ok_or(Failure::InvalidResponse)
}
fn public(row: &Value) -> bool {
    row.is_object()
        && [
            "isAdult",
            "adult",
            "nsfw",
            "drm",
            "isDrm",
            "isEncrypted",
            "requiresAuth",
            "requiresLogin",
            "premium",
            "isPremium",
            "locked",
            "protected",
            "isPreview",
            "isTrailer",
            "notWebReady",
        ]
        .iter()
        .all(|k| row[*k].is_null() || row[*k] == false)
        && [
            "behaviorHints",
            "headers",
            "proxyHeaders",
            "requestHeaders",
            "license",
            "licenseUrl",
            "widevine",
            "cookies",
            "cookie",
            "referer",
            "referrer",
            "authorization",
            "expiresAt",
            "expires_at",
        ]
        .iter()
        .all(|k| row[*k].is_null())
        && !row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(field)
            .any(|g| g.eq_ignore_ascii_case("hentai"))
}
fn card(row: &Value) -> Option<BookItem> {
    if !public(row) {
        return None;
    }
    let id = row["slug"].as_str().filter(|s| component(s, 90))?;
    let title = ["english", "romaji", "native"]
        .into_iter()
        .find_map(|k| field(&row["title"][k]))?;
    Some(BookItem {
        key: format!("{}/anime/{id}", AniKage::BASE),
        title: title.into(),
        author: None,
        cover_url: raghav::poster(
            &row["coverImage"],
            &["extraLarge", "large"],
            "https://s4.anilist.co/file/anilistcdn/media/anime/cover/",
        ),
    })
}
fn browse(text: &str, page: u32) -> Result<BookPage> {
    let url = utilities::query(&format!("{API}/browse"), "q", text)
        .map_err(|_| Failure::InvalidResponse)?;
    let body = raghav::json(HostHttpRequest::get(format!(
        "{url}&sort=popularity&page={page}&limit=25&adult=false"
    )))?;
    let rows = body["data"].as_array().ok_or(Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let books: Vec<_> = rows
        .iter()
        .filter_map(card)
        .filter(|b| seen.insert(b.key.clone()))
        .take(25)
        .collect();
    let has_next_page = !books.is_empty()
        && body["count"]
            .as_u64()
            .is_some_and(|n| n > u64::from(page) * 25);
    Ok(BookPage {
        books,
        has_next_page,
    })
}
impl Site for AniKage {
    const ID: &'static str = "org.omnira.en.anikage";
    const NAME: &'static str = "AniKage";
    const BASE: &'static str = "https://anikage.cc";
    const INFO: &'static str = "Browse AniKage and select an episode, server and audio version.";
    const LANG: &'static str = "en";
    const LISTS: &'static [(&'static str, &'static str)] = &[("popular", "Popular")];
    const PLAYBACK_STEPS: bool = true;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    fn list(section: &str, page: u32) -> Result<BookPage> {
        if section != "popular" {
            return Err(Failure::Unsupported);
        }
        browse("", page)
    }
    fn search(query: &str, page: u32) -> Result<BookPage> {
        browse(query, page)
    }
    fn kind(path: &str) -> Result<&'static str> {
        slug(path).map(|_| "anime")
    }
    fn details(path: &str) -> Result<BookDetails> {
        let body = read(slug(path)?)?;
        let row = &body["anime"];
        let item = card(row).ok_or(Failure::Unavailable)?;
        if item.key != format!("{}/{path}", Self::BASE) {
            return Err(Failure::Stale);
        }
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            cover_url: item.cover_url,
            author: None,
            description: row["description"]
                .as_str()
                .filter(|s| s.len() <= 16384 && !s.contains(['<', '>']))
                .map(str::to_owned),
            status: field(&row["status"]).map(str::to_owned),
            genres: row["genres"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(field)
                .take(40)
                .map(str::to_owned)
                .collect(),
        })
    }
    fn episodes(req: &Request) -> Result<Page> {
        index(req)
    }
    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page> {
        if provider != PROVIDER {
            return Err(Failure::Permission);
        }
        resolve(req, handle)
    }
}

fn servers(path: &str) -> Result<BTreeMap<(String, String), String>> {
    let doc = read(&format!("{path}/servers"))?;
    let mut out = BTreeMap::new();
    for row in doc["servers"].as_array().ok_or(Failure::InvalidResponse)? {
        if !public(row) {
            continue;
        }
        let Some(id) = row["id"].as_str().filter(|s| component(s, 32)) else {
            continue;
        };
        let provider = match row["providerId"].as_str() {
            None if row["providerId"].is_null() => id,
            Some("") => id,
            Some(p) if component(p, 32) => p,
            _ => continue,
        };
        for audio in ["sub", "dub"] {
            let types = &row["subTypes"];
            if !types.is_null()
                && !types
                    .as_array()
                    .is_some_and(|a| a.is_empty() || a.iter().any(|t| t == audio))
            {
                continue;
            }
            if let Some(prev) = out.insert((id.to_owned(), audio.to_owned()), provider.to_owned())
                && prev != provider
            {
                return Err(Failure::Stale);
            }
        }
    }
    Ok(out)
}

fn index(req: &Request) -> Result<Page> {
    let id = slug(&req.work_key)?;
    let response = read(&format!("{id}/episodes"))?;
    let mut entries = BTreeMap::new();
    for ep in response.as_array().ok_or(Failure::InvalidResponse)? {
        if !public(ep) {
            continue;
        }
        if let Some(n) = ep["number"].as_u64().filter(|n| (1..=999999).contains(n)) {
            entries.entry(n).or_insert_with(|| {
                field(&ep["title"])
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("Episode {n}"))
            });
        }
    }
    if let Some(cursor) = &req.cursor {
        let n = cursor
            .strip_prefix('e')
            .and_then(positive)
            .map(u64::from)
            .filter(|n| entries.contains_key(n))
            .ok_or(Failure::Stale)?;
        entries.retain(|k, _| *k > n);
    }
    let edition = Edition::anime();
    let mut page: Page = edition.work(&req.work_key, id, vec![]).into();
    page.work.metadata.insert(
        "omnira.playback.provider.anikage".into(),
        MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), AniKage::BASE.into())]),
        },
    );
    let prefix = if steps::FEATURE.supported() {
        "steps."
    } else {
        ""
    };
    // One episode list and at most three server lists. No speculative source requests.
    let more = entries.len() > 3;
    for (number, title) in entries.into_iter().take(3) {
        let key = format!("e{number}");
        if more {
            page.next_cursor = Some(key.clone())
        }
        let choices = match servers(&format!("{id}/episodes/{number}")) {
            Ok(v) => v,
            Err(e) if steps::missing(&e) => continue,
            Err(e) => return Err(e),
        };
        let mut tracks = vec![];
        for audio in ["sub", "dub"] {
            for ((server, voice), p) in &choices {
                if audio != voice {
                    continue;
                }
                let mode = if audio == "dub" { "Dub" } else { "Sub" };
                let mut track = Track::playback_server(
                    &format!("{audio}.{server}"),
                    "video",
                    &format!("{mode} {server}"),
                    &format!("builtin.anikage.{prefix}{id}.{number}.{audio}.{server}.{p}"),
                )?;
                track.seekable = true;
                tracks.push(track);
                if tracks.len() > 64 {
                    return Err(Failure::InvalidResponse);
                }
            }
        }
        if !tracks.is_empty() {
            let mut part = edition.part(&key, &title, vec![edition.segment("main", tracks)]);
            part.number = Some(number.to_string());
            page.work.parts.push(part);
        }
    }
    if page.work.parts.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(page)
}

fn language(label: &str) -> Option<&str> {
    match label.to_ascii_lowercase().as_str() {
        "english" | "english cc" => Some("en"),
        "spanish" => Some("es"),
        "japanese" => Some("ja"),
        "indonesian" => Some("id"),
        "french" => Some("fr"),
        "hindi" => Some("hi"),
        "portuguese" => Some("pt"),
        _ => media::language(label).filter(|v| {
            v.split(['-', '_']).next().is_some_and(|s| {
                (2..=3).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic())
            })
        }),
    }
}

fn tracks(body: &Value, server: &str, mode: &str) -> (Vec<Track>, Vec<Track>) {
    let mut videos = vec![];
    let mut subs = vec![];
    for row in body["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| public(r))
    {
        let Some(url) = row["url"].as_str() else {
            continue;
        };
        let declared = match row["type"].as_str() {
            Some("hls" | "m3u8") => Some("hls"),
            Some("mp4") => Some("mp4"),
            Some("video" | "") | None if row["isM3U8"] == true => Some("hls"),
            Some("video" | "") | None => None,
            _ => continue,
        };
        let quality = field(&row["quality"])
            .or_else(|| field(&row["label"]))
            .and_then(media::quality);
        let lang = field(&row["audio"]).and_then(language);
        if let Some(mut t) = media::video(url, declared, server, quality, None, lang, "") {
            t.edition = Some(mode.into());
            t.seekable = true;
            videos.push(t);
        }
    }
    // Offer only exact pages known to a registered player, never an arbitrary iframe.
    for (key, field) in [
        ("embeds", "url"),
        ("embedOptions", "url"),
        ("sources", "embedUrl"),
    ] {
        for row in body[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| public(r))
        {
            if let Some(url) = row[field].as_str()
                && let Some(player) = players::registered(url)
                && let Ok(t) = player.proposed(url)
            {
                videos.push(t);
            }
        }
    }
    for sub in body["subtitles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| public(r))
    {
        if let Some(url) = sub["file"].as_str()
            && let Some(lang) = field(&sub["label"]).and_then(language)
            && let Some(track) = media::caption(url, lang, None)
        {
            subs.push(track);
        }
    }
    (videos, subs)
}

fn resolve(req: &Request, handle: &str) -> Result<Page> {
    let raw = handle
        .strip_prefix("builtin.anikage.")
        .ok_or(Failure::Permission)?;
    let extended = raw.strip_prefix("steps.");
    if extended.is_some() && !steps::FEATURE.supported() {
        return Err(Failure::Permission);
    }
    let fields = extended.unwrap_or(raw).split('.').collect::<Vec<_>>();
    let [id, n, audio, server, provider] = fields[..] else {
        return Err(Failure::Permission);
    };
    if !component(id, 90)
        || positive(n).is_none_or(|n| n > 999999)
        || !matches!(audio, "sub" | "dub")
        || !component(server, 32)
        || !component(provider, 32)
    {
        return Err(Failure::Permission);
    }
    let path = format!("{id}/episodes/{n}");
    let available = servers(&path)?;
    if available
        .get(&(server.into(), audio.into()))
        .map(String::as_str)
        != Some(provider)
    {
        return Err(Failure::Stale);
    }
    let fetch = |s: &str| {
        read(&format!(
            "{path}/sources?provider={provider}&lang={audio}&server={s}"
        ))
    };
    let base = fetch(server)?;
    if base["stale"] == true {
        return Err(Failure::Stale);
    }
    if !public(&base) {
        return Err(Failure::Unavailable);
    }
    let mode = if audio == "dub" { "Dub" } else { "Sub" };
    let (mut rows, mut captions) = tracks(&base, server, mode);
    if extended.is_some() {
        let mut seen = BTreeSet::from([server]);
        for mirror in base["mirrors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| component(s, 32) && seen.insert(*s))
            .take(2)
        {
            let response = match fetch(mirror) {
                Ok(doc) if public(&doc) && doc["stale"] != true => doc,
                Ok(_) => continue,
                Err(e) if steps::missing(&e) => continue,
                Err(e) => return Err(e),
            };
            let (other, subs) = tracks(&response, mirror, mode);
            if other.is_empty() {
                continue;
            }
            // The player shares sidecars within a selection. Never mix different cuts.
            if rows.is_empty() {
                captions = subs
            } else {
                captions.retain(|cc| subs.iter().any(|t| t.key == cc.key && t.url == cc.url))
            }
            rows.extend(other);
        }
    }
    if rows.is_empty() {
        return Err(Failure::Unavailable);
    }
    rows.extend(captions);
    let mut keys = BTreeSet::new();
    let mut urls = BTreeSet::new();
    rows.retain(|t| {
        keys.insert(t.key.clone()) && t.url.as_ref().is_none_or(|s| urls.insert(s.clone()))
    });
    routing::selected(req, Edition::anime(), "AniKage", rows)
}
omnira_source_sdk::export_extended_source!(Guest<AniKage>);

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_public_identifiers() {
        for bad in [
            "anime/",
            "anime//abc",
            "anime/../x",
            "anime/x?foo",
            "title/a",
            "anime/a.b",
        ] {
            assert!(slug(bad).is_err());
        }
        assert_eq!(slug("anime/sky-1"), Ok("sky-1"));
        assert!(
            card(&json!({"slug":"sky","title":{"english":"Sky"},"genres":["Hentai"]})).is_none()
        );
    }
    #[test]
    fn skip_protected_and_conflicting_formats() {
        let response = json!({"sources":[
            {"url":"https://cdn.example.test/one.mp4","isM3U8":true},
            {"url":"https://cdn.example.test/two.mp4","headers":{"Referer":"required"}},
            {"url":"https://cdn.example.test/three.mp4","isDrm":true},
            {"url":"https://cdn.example.test/four.mp4","audio":"English","quality":"720p"}
        ],"subtitles":[{"file":"https://cdn.example.test/song.mp4","label":"en"}]});
        let (rows, subs) = tracks(&response, "sky", "Dub");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].language.as_deref(), Some("en"));
        assert_eq!(rows[0].label, "720p");
        assert!(subs.is_empty());
    }
}

#[test]
fn popular_search_and_detail_cards_keep_the_public_poster_before_host_policy() {
    let data: Value = serde_json::from_str(include_str!("../cases.json")).expect("fixture");
    for name in ["popular-page", "search", "details"] {
        let case = data["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .find(|c| c["name"] == name)
            .expect("poster case");
        let body: Value =
            serde_json::from_str(case["responses"][0]["body"].as_str().expect("body"))
                .expect("response");
        let row = if name == "details" {
            &body["anime"]
        } else {
            &body["data"][0]
        };
        assert_eq!(
            card(row).expect("public card").cover_url.as_deref(),
            Some("https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/test.jpg")
        );
    }
}
