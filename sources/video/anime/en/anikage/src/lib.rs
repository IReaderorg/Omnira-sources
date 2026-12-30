// SPDX-License-Identifier: Apache-2.0
//! Independent AniKage JSON client. Only an explicit server selection loads sources.
mod cover;
mod selection;
use omnira_regional_video::{
    Guest, Site,
    raghav::{self, Result, positive},
    web::steps,
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{MetadataValue, Page, Request, Track},
    host::utilities,
    protocol::{BookDetails, BookItem, BookPage, HostHttpRequest},
    templates::media::Edition,
};
use selection::{Choice, component, field, fresh, matches_episode, public, read, servers};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

struct AniKage;
const API: &str = "https://anikage.cc/api/media/anime";
const PROVIDER: &str = "anikage";

fn slug(path: &str) -> Result<&str> {
    path.strip_prefix("anime/")
        .filter(|s| component(s, 90))
        .ok_or(Failure::InvalidResponse)
}
fn envelope(row: &Value) -> Result<()> {
    if !row.is_object() {
        return Err(Failure::InvalidResponse);
    }
    if !fresh(row) {
        return Err(Failure::Stale);
    }
    if !public(row) {
        return Err(Failure::Unavailable);
    }
    Ok(())
}

fn card(row: &Value) -> Option<BookItem> {
    if !public(row) || !fresh(row) {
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
        cover_url: cover::for_work(&row["coverImage"], row["anilistId"].as_u64()),
    })
}
fn browse(text: &str, page: u32) -> Result<BookPage> {
    let url = utilities::query(&format!("{API}/browse"), "q", text)
        .map_err(|_| Failure::InvalidResponse)?;
    let body = raghav::json(HostHttpRequest::get(format!(
        "{url}&sort=popularity&page={page}&limit=25&adult=false"
    )))?;
    envelope(&body)?;
    let rows = body["data"].as_array().ok_or(Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let books: Vec<_> = rows
        .iter()
        .filter_map(card)
        .filter(|b| seen.insert(b.key.clone()))
        .take(25)
        .collect();
    let count = body["count"]
        .as_u64()
        .or_else(|| body["count"].as_str().and_then(positive).map(u64::from));
    let has_next_page =
        !rows.is_empty() && page < 1000 && count.is_some_and(|n| n > u64::from(page) * 25);
    Ok(BookPage {
        books,
        has_next_page,
    })
}
impl Site for AniKage {
    const ID: &'static str = "org.omnira.en.anikage";
    const NAME: &'static str = "AniKage";
    const BASE: &'static str = selection::ORIGIN;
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
        envelope(&body)?;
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

fn index(req: &Request) -> Result<Page> {
    let id = slug(&req.work_key)?;
    let response = read(&format!("{id}/episodes"))?;
    let mut entries = BTreeMap::new();
    for ep in response.as_array().ok_or(Failure::InvalidResponse)? {
        if !public(ep) || !fresh(ep) {
            continue;
        }
        let n = match &ep["number"] {
            Value::String(raw) => positive(raw),
            value => value.as_u64().and_then(|n| u32::try_from(n).ok()),
        };
        if let Some(n) = n.filter(|n| (1..=999999).contains(n))
            && matches_episode(ep, id, n)
        {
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
    let mut listed = Vec::new();
    for (number, title) in entries.into_iter().take(3) {
        let key = format!("e{number}");
        if more {
            page.next_cursor = Some(key.clone());
            listed.push((key.clone(), number, title.clone()));
        }
        let choices = match servers(id, number) {
            Ok(v) => v,
            Err(Failure::Stale) => continue,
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
    // A page with a continuation must include real parts. If all three
    // directory lookups missed, return only the catalogued episodes with
    // no players so the reader can still advance to the next group.
    if page.work.parts.is_empty() {
        if !more {
            return Err(Failure::Unavailable);
        }
        for (key, number, title) in listed {
            let mut part = edition.part(&key, &title, vec![]);
            part.number = Some(number.to_string());
            page.work.parts.push(part);
        }
    }
    Ok(page)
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
    let number = positive(n).ok_or(Failure::Permission)?;
    let available = servers(id, number)?;
    if available
        .get(&(server.into(), audio.into()))
        .map(String::as_str)
        != Some(provider)
    {
        return Err(Failure::Stale);
    }
    Choice {
        slug: id,
        number,
        server,
        provider,
        audio,
    }
    .load(if extended.is_some() { 2 } else { 0 })?
    .selected(req, "AniKage")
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
        let selection = Choice {
            slug: "sky",
            number: 2,
            server: "sky",
            provider: "sky",
            audio: "dub",
        }
        .tracks(&response, "sky", &selection::Renditions::default());
        let rows = selection.videos;
        let subs = selection.captions;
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

#[test]
fn artwork_fallback_skips_a_different_anilist_work() {
    let row = serde_json::json!({
        "id":831, "anilistId":831,"slug":"sky","title":{"romaji":"Sky"},
        "coverImage":{
            "extraLarge":"https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx8310-other.jpg",
            "large":"https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx831-own.jpg?1700000000",
        }
    });
    assert_eq!(
        card(&row).expect("public row").cover_url.as_deref(),
        Some("https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx831-own.jpg")
    );
}
