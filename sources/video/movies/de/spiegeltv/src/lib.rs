// SPDX-License-Identifier: GPL-3.0-or-later
//! SPIEGEL TV. Only a freely accessible article with one public JW media
//! reference can advertise a video. No iframe traversal or token handling.
use europe_video::{
    BroadcastFiles, Fail, Programme, Result, Service, Video, decode, get, get_projected, get_timed,
    https, identifier, language, media_format,
    publication::{self, ResponseTime},
    text, video,
};
use omnira_source_sdk::{
    host::html::Node,
    protocol::{BookDetails, BookItem, BookPage},
    templates::{
        media::{Edition, subtitle},
        playback::Links,
    },
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const WEB: &str = "https://www.spiegel.de";
const PLAYER: &str = "https://cdn.jwplayer.com";
const PAGE: u32 = 20;
struct Spiegel;
type Guest = Video<Spiegel>;
omnira_source_sdk::export_extended_source!(Guest);

// Current articles have a slug followed by the search result's UUID.
// Do not generalize this to arbitrary extensionless service paths.
fn article_uuid(path: &str) -> Option<&str> {
    let (slug, id) = path.rsplit('/').next()?.rsplit_once("-a-")?;
    (!slug.is_empty()
        && id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        }))
    .then_some(id)
}

fn article_path(path: &str) -> bool {
    path.len() <= 256
        && path.contains('/')
        && (path.ends_with(".html") || article_uuid(path).is_some())
        && path.split('/').all(|p| {
            !p.is_empty()
                && !p.starts_with('.')
                && !p.contains("..")
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
}

fn card(item: &Value, seen: &mut BTreeSet<String>) -> Option<BookItem> {
    let url = item["url"].as_str()?;
    let path = url
        .strip_prefix(WEB)
        .unwrap_or(url)
        .strip_prefix('/')?
        .split(['?', '#'])
        .next()?;
    if !article_path(path) {
        return None;
    }
    if let Some(id) = article_uuid(path)
        && item["id"].as_str() != Some(id)
    {
        return None;
    }
    let title = text(item["heading"].as_str()?, 256)?;
    let key = format!("{WEB}/{path}");
    seen.insert(key.clone()).then(|| BookItem {
        key,
        title: title.into(),
        author: None,
        cover_url: picture(&item["header_image"]),
    })
}

fn picture(field: &Value) -> Option<String> {
    let images = field
        .as_array()
        .map_or(std::slice::from_ref(field), Vec::as_slice);
    images.iter().take(16).find_map(|image| {
        let raw = image.as_str().or_else(|| image["url"].as_str())?;
        let path = raw.strip_prefix(WEB).unwrap_or(raw);
        if !path.starts_with('/') || path.starts_with("//") || path.contains('?') {
            return None;
        }
        let url = format!("{WEB}{path}");
        https(&url)?;
        Some(url)
    })
}

fn search_page(body: &str, page: u32) -> Result<BookPage> {
    let doc: Value = decode(body)?;
    let rows = doc["results"].as_array().ok_or(Fail::InvalidResponse)?;
    let total = doc["num_results"].as_u64().ok_or(Fail::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let books = rows
        .iter()
        .take(PAGE as usize)
        .filter_map(|item| {
            if item["style"] != "video"
                || item["is_live"] == true
                || !item["access_level"].as_str()?.eq_ignore_ascii_case("free")
            {
                return None;
            }
            card(item, &mut seen)
        })
        .collect();
    Ok(BookPage {
        books,
        has_next_page: page < 1000 && total > u64::from(PAGE * page),
    })
}

fn media_id(id: &str) -> bool {
    id.len() == 8 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn matches_page(row: &Value, key: &str) -> Result<bool> {
    let binding = &row["mainEntityOfPage"];
    if binding.is_null() {
        return Ok(false);
    }
    let canonical = binding.as_str().or_else(|| binding["@id"].as_str());
    if canonical.and_then(|url| url.split(['?', '#']).next()) != Some(key) {
        return Err(Fail::Stale);
    }
    Ok(true)
}

fn article(scripts: impl IntoIterator<Item = String>, path: &str) -> Result<(BookDetails, String)> {
    let mut article = None;
    let mut player = None;
    let mut bytes = 0;
    let mut rows = 0;
    for (group, raw) in scripts.into_iter().enumerate() {
        bytes += raw.len();
        if bytes > 512 * 1024 || group >= 16 {
            return Err(Fail::InvalidResponse);
        }
        let doc: Value = decode(&raw)?;
        let nodes = match doc {
            Value::Array(items) => items,
            Value::Object(mut root) => match root.remove("@graph") {
                Some(Value::Array(items)) => items,
                None => vec![Value::Object(root)],
                _ => return Err(Fail::InvalidResponse),
            },
            _ => return Err(Fail::InvalidResponse),
        };
        rows += nodes.len();
        if rows > 64 {
            return Err(Fail::InvalidResponse);
        }
        for item in nodes {
            let slot = match item["@type"].as_str() {
                Some("NewsArticle") => &mut article,
                Some("VideoObject") => &mut player,
                _ => continue,
            };
            if slot.replace((group, item)).is_some() {
                return Err(Fail::Stale);
            }
        }
    }
    let (news_group, meta) = article.ok_or(Fail::Unavailable)?;
    if meta["isAccessibleForFree"] != true || restricted(&meta) {
        return Err(Fail::Subscription);
    }
    let key = format!("{WEB}/{path}");
    let news_bound = matches_page(&meta, &key)?;
    if !meta["url"].is_null()
        && meta["url"]
            .as_str()
            .and_then(|u| u.split(['?', '#']).next())
            != Some(&key)
    {
        return Err(Fail::Stale);
    }
    // A single VideoObject can be inline on the NewsArticle. Reject
    // conflicting or ambiguous declarations instead of picking a player.
    if !meta["video"].is_null() {
        let nested = match &meta["video"] {
            Value::Array(v) if v.len() == 1 => &v[0],
            v if v.is_object() => v,
            _ => return Err(Fail::Stale),
        };
        if nested["@type"] == "VideoObject" {
            if !news_bound && meta["url"].is_null() {
                return Err(Fail::Stale);
            }
            if player.is_some() {
                return Err(Fail::Stale);
            }
            player = Some((news_group, nested.clone()));
        }
    }
    let (video_group, video) = player.ok_or(Fail::Unavailable)?;
    let video_bound = matches_page(&video, &key)?;
    // Never borrow an unrelated player's access decision from another script.
    if news_group != video_group && !(news_bound && video_bound) {
        return Err(Fail::Stale);
    }
    if !matches!(
        video["isAccessibleForFree"],
        Value::Null | Value::Bool(true)
    ) || restricted(&video)
    {
        return Err(Fail::Permission);
    }
    let url = video["contentUrl"].as_str().ok_or(Fail::Unavailable)?;
    let id = url
        .strip_prefix(PLAYER)
        .and_then(|v| v.strip_prefix("/manifests/"))
        .and_then(|v| v.strip_suffix(".m3u8"))
        .filter(|s| media_id(s))
        .ok_or(Fail::Permission)?;
    let title = meta["headline"]
        .as_str()
        .and_then(|s| text(s, 256))
        .ok_or(Fail::InvalidResponse)?;
    let mut unique = BTreeSet::new();
    let genres = [&meta, &video]
        .into_iter()
        .flat_map(|item| {
            item["keywords"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .chain(item["articleSection"].as_str())
        })
        .filter_map(|s| text(s, 96))
        .filter(|s| unique.insert(*s))
        .take(32)
        .map(str::to_owned)
        .collect();
    Ok((
        BookDetails {
            key,
            title: title.into(),
            author: None,
            cover_url: picture(&meta["image"]).or_else(|| picture(&video["thumbnailUrl"])),
            status: None,
            genres,
            description: video["description"]
                .as_str()
                .filter(|s| s.len() <= 16_384 && !s.trim().is_empty())
                .map(str::to_owned),
        },
        id.into(),
    ))
}

fn load(path: &str) -> Result<(BookDetails, String)> {
    if !article_path(path) {
        return Err(Fail::Permission);
    }
    let raw = get(&format!("{WEB}/{path}"))?;
    let doc = Node::parse(&raw).map_err(|_| Fail::InvalidResponse)?;
    let scripts = doc
        .select("script[type='application/ld+json']")
        .map_err(|_| Fail::InvalidResponse)?;
    article(scripts.iter().map(|node| node.text()), path)
}

fn restricted(item: &Value) -> bool {
    [
        "keySystems",
        "licenseUrl",
        "headers",
        "requestHeaders",
        "referrer",
        "referer",
    ]
    .iter()
    .any(|field| !item[*field].is_null())
        || [
            "isLive",
            "drm",
            "requiresSubscription",
            "requiresLogin",
            "premium",
            "private",
            "blocked",
            "requiresAuth",
            "encrypted",
            "isTrailer",
            "isPreview",
        ]
        .iter()
        .any(|field| !matches!(item[*field], Value::Null | Value::Bool(false)))
}

// Only explicit publisher fields count. Never parse a media URL for
// a signature or a timestamp. UTC text and Unix seconds are both used.
fn deadline(row: &Value, clock: ResponseTime) -> Result<Option<u64>> {
    let start = match &row["availableFrom"] {
        Value::Null => None,
        Value::String(s) => Some(s.as_str()),
        _ => return Err(Fail::InvalidResponse),
    };
    clock.window(start, None)?;
    let mut earliest: Option<u64> = None;
    for field in ["expires", "expiresAt", "availabilityEnds"] {
        let end = match &row[field] {
            Value::Null => continue,
            Value::String(s) => clock.window(None, Some(s))?,
            Value::Number(n) => {
                clock.bounds(None, Some(n.as_u64().ok_or(Fail::InvalidResponse)?))?
            }
            _ => return Err(Fail::InvalidResponse),
        };
        earliest = earliest.into_iter().chain(end).min();
    }
    Ok(earliest)
}

fn file_key(row: &Value) -> Option<&str> {
    row["file"].as_str().and_then(https)?.split('?').next()
}

fn playlist_at(id: &str, raw: &str, clock: ResponseTime, links: &mut Links) -> Result<()> {
    let data: Value = decode(raw)?;
    let rows = data["playlist"].as_array().ok_or(Fail::Unavailable)?;
    if rows.len() > 32 {
        return Err(Fail::InvalidResponse);
    }
    let mut matching = rows.iter().filter(|v| v["mediaid"] == id);
    let item = matching.next().ok_or(Fail::Stale)?;
    if matching.next().is_some() {
        return Err(Fail::Stale);
    }
    let unrelated = |row: &Value| !row["mediaid"].is_null() && row["mediaid"] != id;
    if restricted(&data) || unrelated(&data) || restricted(item) {
        return Err(Fail::Permission);
    }
    let end = deadline(&data, clock)?
        .into_iter()
        .chain(deadline(item, clock)?)
        .min();
    let mut files = BroadcastFiles::until(end);
    let mut denied = BTreeSet::new();
    let mut deadlines = BTreeMap::<&str, u64>::new();
    for (name, limit) in [("sources", 256), ("tracks", 64)] {
        let Some(rows) = item[name].as_array() else {
            continue;
        };
        if rows.len() > limit {
            return Err(Fail::InvalidResponse);
        }
        for row in rows {
            let Some(path) = file_key(row) else { continue };
            if restricted(row) || unrelated(row) {
                denied.insert(path);
                continue;
            }
            match deadline(row, clock) {
                Err(_) => {
                    denied.insert(path);
                }
                Ok(Some(end)) => {
                    deadlines
                        .entry(path)
                        .and_modify(|prior| *prior = (*prior).min(end))
                        .or_insert(end);
                }
                Ok(None) => {}
            }
        }
    }

    let mut video_count = 0;
    for entry in item["sources"].as_array().into_iter().flatten().take(256) {
        let Some(path) = file_key(entry).filter(|key| !denied.contains(key)) else {
            continue;
        };
        let Some(url) = entry["file"].as_str().and_then(https) else {
            continue;
        };
        let media_type = entry["type"].as_str().unwrap_or_default();
        let Some(fmt @ ("mp4" | "webm" | "hls")) = media_format(url, media_type) else {
            continue;
        };
        let size = entry["width"]
            .as_u64()
            .zip(entry["height"].as_u64())
            .filter(|(w, h)| (1..=65536).contains(w) && (1..=65536).contains(h));
        let height = entry["height"]
            .as_u64()
            .filter(|h| (1..=65536).contains(h))
            .unwrap_or_default();
        let label = entry["label"]
            .as_str()
            .and_then(|s| text(s, 96))
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if height > 0 {
                    format!("{height}p")
                } else {
                    fmt.to_uppercase()
                }
            });
        let variant = entry["label"]
            .as_str()
            .filter(|s| identifier(s) && s.len() <= 32)
            .unwrap_or("default");
        let lang = entry["srclang"].as_str().and_then(language);
        let original = size.map_or(0, |(_, h)| h);
        let key = format!("jw-{fmt}-{original}-{variant}");
        let label = if let Some(lang) = lang {
            format!("{label} · {lang}")
        } else {
            label
        };
        let mut track = video(&key, &label, url, fmt)?;
        track.language = lang.map(str::to_owned);
        if let Some((w, h)) = size {
            track.width = Some(w as u32);
            track.height = Some(h as u32);
        }
        publication::restrict(&mut track, deadlines.get(path).copied())?;
        if files.offer_variant(track, None, Some(&label)) {
            video_count += 1;
            if video_count == 48 {
                break;
            }
        }
    }
    if !files.has_video() {
        return Err(Fail::Unavailable);
    }
    for item in item["tracks"].as_array().into_iter().flatten().take(64) {
        let Some(path) = file_key(item).filter(|key| !denied.contains(key)) else {
            continue;
        };
        if !matches!(item["kind"].as_str(), Some("captions" | "subtitles")) {
            continue;
        }
        let Some(url) = item["file"].as_str().and_then(https) else {
            continue;
        };
        let Some(kind @ ("vtt" | "srt")) = europe_video::format_from_url(url) else {
            continue;
        };
        let lang = item["srclang"].as_str().and_then(language).unwrap_or("und");
        let key = format!("sub-{lang}-{kind}");
        let mut caption = subtitle(&key, lang, kind, url.into());
        if let Some(label) = item["label"].as_str().and_then(|s| text(s, 96)) {
            caption.label = label.into();
        }
        if item["kind"] == "captions" {
            caption.label.push_str(" · CC");
        }
        publication::restrict(&mut caption, deadlines.get(path).copied())?;
        files.offer_variant(caption, None, item["kind"].as_str());
    }
    files.publish(links)
}

impl Service for Spiegel {
    const VERSION: u32 = 6;
    const OPTIONAL_FEATURES: &'static [omnira_source_sdk::capabilities::Feature] =
        &[publication::TIME_UTILITY];
    const ID: &'static str = "org.omnira.de.spiegeltv";
    const NAME: &'static str = "SPIEGEL TV";
    const LANGUAGE: &'static str = "de";
    const DESCRIPTION: &'static str = "Öffentlich zugängliche SPIEGEL-Videos und Reportagen.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[("latest", "SPIEGEL TV")];
    const HOME_FIELDS: &'static [&'static str] = &[
        "num_results",
        "results.style",
        "results.access_level",
        "results.is_live",
        "results.url",
        "results.id",
        "results.header_image",
        "results.heading",
    ];
    const ORIGINS: &'static [&'static str] = &[WEB];
    const PROVIDER: &'static str = "spiegeltv";
    const RESOLVER: &'static str = PLAYER;
    fn supports(id: &str, series: bool) -> bool {
        !series && media_id(id)
    }
    fn browse(_: &str, page: u32) -> Result<BookPage> {
        // The unpaged topic HTML exceeds the host budget before DOM selection.
        // Use the publisher's own paged search without requesting that page.
        Self::search("SPIEGEL%20TV", page)
    }
    fn search(encoded: &str, page: u32) -> Result<BookPage> {
        let raw = get_projected(
            &format!(
                "{WEB}/services/sitesearch/search?q={encoded}&segments=spon&page_size={PAGE}&page={page}"
            ),
            Self::HOME_FIELDS,
        )?;
        search_page(&raw, page)
    }
    fn edition(path: &str) -> Result<Edition<'static>> {
        if !article_path(path) {
            return Err(Fail::Permission);
        }
        Ok(Edition::movie())
    }
    fn details(path: &str) -> Result<BookDetails> {
        Ok(load(path)?.0)
    }
    fn programmes(path: &str) -> Result<Vec<Programme>> {
        let (doc, id) = load(path)?;
        Ok(vec![Programme::single(&id, &doc.title)])
    }
    fn selected(id: &str, series: bool, links: &mut Links) -> Result<()> {
        if series || !media_id(id) {
            return Err(Fail::Permission);
        }
        let (raw, clock) = get_timed(&format!("{PLAYER}/v2/media/{id}"))?;
        playlist_at(id, &raw, clock, links)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playlist(id: &str, raw: &str, links: &mut Links) -> Result<()> {
        playlist_at(id, raw, Default::default(), links)
    }

    fn article(raw: &str, path: &str) -> Result<(BookDetails, String)> {
        super::article([raw.to_owned()], path)
    }

    #[test]
    fn separate_player_must_be_bound_to_the_same_free_article() {
        let news = r#"{"@type":"NewsArticle","isAccessibleForFree":true,"mainEntityOfPage":"https://www.spiegel.de/video/test.html","headline":"Test"}"#;
        let film = r#"{"@type":"VideoObject","mainEntityOfPage":{"@id":"https://www.spiegel.de/video/test.html"},"contentUrl":"https://cdn.jwplayer.com/manifests/AbCd1234.m3u8"}"#;
        let check = |player| super::article([news.to_owned(), player], "video/test.html");
        assert_eq!(check(film.to_owned()).expect("bound film").1, "AbCd1234");
        assert!(matches!(
            check(film.replace("test.html", "other.html")),
            Err(Fail::Stale)
        ));
        assert!(matches!(
            check(film.replace("mainEntityOfPage", "unrelated")),
            Err(Fail::Stale)
        ));
    }

    #[test]
    fn search_keeps_free_video_pages_and_the_page_count() {
        let data = r#"{"num_results":31,"results":[
            {"style":"video","heading":"A","access_level":"FREE","url":"/video/title-a-story.html?tracking=example"},
            {"style":"article","heading":"B","access_level":"free","url":"/video/other.html"},
            {"style":"video","heading":"C","access_level":"plus","url":"/video/restricted.html"},
            {"style":"video","heading":"D","access_level":"free","url":"https://other.test/video/other.html"},
            {"style":"video","heading":"E","access_level":"free","url":"/video/../../other.html"}
        ]}"#;
        let page = search_page(data, 1).expect("search");
        assert_eq!(page.books.len(), 1);
        assert_eq!(
            page.books[0].key,
            "https://www.spiegel.de/video/title-a-story.html"
        );
        assert!(page.has_next_page);
        assert!(!search_page(data, 2).expect("final page").has_next_page);
    }
    #[test]
    fn access_and_player_must_be_explicit_and_match() {
        let raw = r#"[{"@type":"NewsArticle","headline":"Village","isAccessibleForFree":true},
            {"@type":"VideoObject","contentUrl":"https://cdn.jwplayer.com/manifests/AbCd1234.m3u8"}]"#;
        assert_eq!(
            article(raw, "video/report.html").expect("data").1,
            "AbCd1234"
        );
        assert!(matches!(
            article(&raw.replace("true", "false"), "video/report.html"),
            Err(Fail::Subscription)
        ));
        assert!(
            article(
                &raw.replace("cdn.jwplayer.com", "other.test"),
                "video/report.html"
            )
            .is_err()
        );
        assert!(
            article(
                &raw.replace("AbCd1234.m3u8", "AbCd1234.m3u8?key=hidden"),
                "video/report.html"
            )
            .is_err()
        );
    }
    #[test]
    fn only_the_selected_item_is_resolved() {
        let raw = r#"{"playlist":[
            {"mediaid":"Wrong123","sources":[{"file":"https://cdn.test/unrelated.mp4","type":"video/mp4"}]},
            {"mediaid":"AbCd1234","sources":[
              {"file":"https://cdn.test/film.m3u8","type":"application/vnd.apple.mpegurl"},
              {"file":"https://cdn.test/film.mp4","type":"video/mp4","width":1280,"height":720},
              {"file":"https://cdn.test/drm.mp4","type":"video/mp4","drm":{"type":"restricted"}}],
              "tracks":[{"kind":"captions","file":"https://cdn.test/de.vtt","srclang":"de"}]}
        ]}"#;
        let mut links = Links::default();
        playlist("AbCd1234", raw, &mut links).expect("links");
        let tracks = links
            .segment(Edition::movie(), "video")
            .expect("media")
            .tracks;
        assert_eq!(tracks.len(), 3);
        assert!(tracks[0].adaptive);
        assert_eq!(tracks[1].height, Some(720));
        assert_eq!(tracks[2].kind, "subtitle");
        assert!(matches!(
            playlist("Missing1", raw, &mut Links::default()),
            Err(Fail::Stale)
        ));
    }

    #[test]
    fn jw_language_variants_stay_with_one_unambiguous_approved_item() {
        let item = r#"{"mediaid":"AbCd1234","sources":[
            {"type":"video/mp4; codecs=avc1","file":"https://cdn.test/news-de.mp4","height":720,"srclang":"de"},
            {"type":"video/mp4","file":"https://cdn.test/news-en.mp4","height":720,"srclang":"en"},
            {"type":"video/mp4","file":"https://cdn.test/other.mp4","requiresAuth":true}
        ],"tracks":[
            {"kind":"captions","file":"https://cdn.test/cc.vtt","srclang":"de"},
            {"kind":"subtitles","file":"https://cdn.test/sub.vtt","srclang":"de"},
            {"kind":"captions","file":"https://cdn.test/login.vtt","requiresAuth":true}
        ]}"#;
        let mut links = Links::default();
        playlist(
            "AbCd1234",
            &format!(r#"{{"playlist":[{item}]}}"#),
            &mut links,
        )
        .unwrap();
        let tracks = links.segment(Edition::movie(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 4);
        assert_eq!(tracks[0].language.as_deref(), Some("de"));
        assert_eq!(tracks[1].language.as_deref(), Some("en"));
        assert!(tracks[1].label.contains("720p"));
        assert_ne!(tracks[2].key, tracks[3].key);
        let duplicate = format!(r#"{{"playlist":[{item},{item}]}}"#);
        assert!(matches!(
            playlist("AbCd1234", &duplicate, &mut Links::default()),
            Err(Fail::Stale)
        ));
    }

    #[test]
    fn mime_is_optional_but_contradictory_files_and_foreign_captions_are_excluded() {
        let raw = r#"{"playlist":[{"mediaid":"AbCd1234","sources":[
            {"file":"https://cdn.test/a.mp4","type":"text/html"},
            {"file":"https://cdn.test/a.mp4"},
            {"file":"https://cdn.test/b.mp4"},
            {"file":"https://cdn.test/c.mp4"},
            {"file":"https://cdn.test/d.mp4","type":"hls"},
            {"file":"https://cdn.test/e.mp4","mediaid":"Other123"}
        ],"tracks":[
            {"kind":"captions","file":"https://cdn.test/de.vtt","srclang":"de"},
            {"kind":"captions","file":"https://cdn.test/alt.vtt","srclang":"de"},
            {"kind":"captions","file":"https://cdn.test/foreign.vtt","mediaid":"Other123"}
        ]}]}"#;
        let mut links = Links::default();
        playlist("AbCd1234", raw, &mut links).unwrap();
        let rows = links.segment(Edition::movie(), "video").unwrap().tracks;
        assert_eq!(rows.len(), 5);
        assert_eq!(
            rows.iter().map(|t| &t.key).collect::<BTreeSet<_>>().len(),
            5
        );
        assert!(!Spiegel::supports("Other123", true));
    }
}
