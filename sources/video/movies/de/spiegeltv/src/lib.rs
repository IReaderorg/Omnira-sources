// SPDX-License-Identifier: GPL-3.0-or-later
//! SPIEGEL TV. Only a freely accessible article with one public JW media
//! reference can advertise a video. No iframe traversal or token handling.
use europe_video::{
    BroadcastFiles, Fail, Programme, Result, Service, Video, decode, get, https, identifier, language,
    media_format, text, video,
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
use std::collections::BTreeSet;

const WEB: &str = "https://www.spiegel.de";
const PLAYER: &str = "https://cdn.jwplayer.com";
const PAGE: u32 = 20;
struct Spiegel;
type Guest = Video<Spiegel>;
omnira_source_sdk::export_extended_source!(Guest);

fn article_path(path: &str) -> bool {
    path.len() <= 256
        && path.contains('/')
        && path.ends_with(".html")
        && path.split('/').all(|p| {
            !p.is_empty()
                && !p.starts_with('.')
                && !p.contains("..")
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
}

fn card(url: &str, title: &str, seen: &mut BTreeSet<String>) -> Option<BookItem> {
    let path = url
        .strip_prefix(WEB)
        .unwrap_or(url)
        .strip_prefix('/')?
        .split(['?', '#'])
        .next()?;
    if !article_path(path) {
        return None;
    }
    let title = text(title, 256)?;
    let key = format!("{WEB}/{path}");
    seen.insert(key.clone()).then(|| BookItem {
        key,
        title: title.into(),
        author: None,
        cover_url: None,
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
            card(item["url"].as_str()?, item["heading"].as_str()?, &mut seen)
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

fn article(raw: &str, path: &str) -> Result<(BookDetails, String)> {
    let doc: Value = decode(raw)?;
    let items = doc
        .as_array()
        .or_else(|| doc["@graph"].as_array())
        .ok_or(Fail::InvalidResponse)?;
    if items.len() > 64 {
        return Err(Fail::InvalidResponse);
    }
    let mut articles = items.iter().filter(|item| item["@type"] == "NewsArticle");
    let meta = articles.next().ok_or(Fail::Unavailable)?;
    if articles.next().is_some() {
        return Err(Fail::Stale);
    }
    if meta["isAccessibleForFree"] != true {
        return Err(Fail::Subscription);
    }
    let key = format!("{WEB}/{path}");
    if let Some(canonical) = meta["mainEntityOfPage"].as_str()
        && canonical.split(['?', '#']).next() != Some(key.as_str())
    {
        return Err(Fail::Stale);
    }
    let mut videos = items.iter().filter(|item| item["@type"] == "VideoObject");
    let video = videos.next().ok_or(Fail::Unavailable)?;
    if videos.next().is_some()
        || !matches!(video["isAccessibleForFree"], Value::Null | Value::Bool(true))
        || restricted(video)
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
    let genres = [meta, video].into_iter()
        .flat_map(|item| {
            item["keywords"].as_array().into_iter().flatten().filter_map(Value::as_str)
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
            cover_url: None,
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
    let node = doc
        .select_first("script[type='application/ld+json']")
        .map_err(|_| Fail::InvalidResponse)?
        .ok_or(Fail::Unavailable)?;
    let json = node.text();
    if json.len() > 512 * 1024 {
        return Err(Fail::InvalidResponse);
    }
    article(&json, path)
}

fn restricted(item: &Value) -> bool {
    ["drm", "keySystems", "licenseUrl", "headers", "requestHeaders", "referrer", "referer"]
        .iter()
        .any(|field| !item[*field].is_null())
        || ["isLive", "requiresAuth", "encrypted", "isTrailer", "isPreview"]
            .iter()
            .any(|field| !matches!(item[*field], Value::Null | Value::Bool(false)))
}

fn playlist(id: &str, raw: &str, links: &mut Links) -> Result<()> {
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
    if restricted(&data) || restricted(item) {
        return Err(Fail::Permission);
    }
    let mut files = BroadcastFiles::default();
    let mut video_count = 0;
    for entry in item["sources"].as_array().into_iter().flatten().take(256) {
        if restricted(entry) || entry["mediaid"].as_str().is_some_and(|v| v != id) {
            continue;
        }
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
        let height = entry["height"].as_u64()
            .filter(|h| (1..=65536).contains(h)).unwrap_or_default();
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
        let label = if let Some(lang) = lang { format!("{label} · {lang}") } else { label };
        let mut track = video(&key, &label, url, fmt)?;
        track.language = lang.map(str::to_owned);
        if let Some((w, h)) = size {
            track.width = Some(w as u32);
            track.height = Some(h as u32);
        }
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
        if restricted(item) || item["mediaid"].as_str().is_some_and(|v| v != id)
            || !matches!(item["kind"].as_str(), Some("captions" | "subtitles"))
        {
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
        files.offer_variant(caption, None, item["kind"].as_str());
    }
    files.publish(links)
}

impl Service for Spiegel {
    const ID: &'static str = "org.omnira.de.spiegeltv";
    const NAME: &'static str = "SPIEGEL TV";
    const LANGUAGE: &'static str = "de";
    const DESCRIPTION: &'static str = "Öffentlich zugängliche SPIEGEL-Videos und Reportagen.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[("latest", "SPIEGEL TV")];
    const ORIGINS: &'static [&'static str] = &[WEB];
    const PROVIDER: &'static str = "spiegeltv";
    const RESOLVER: &'static str = PLAYER;
    fn supports(id: &str, series: bool) -> bool {
        !series && media_id(id)
    }
    fn browse(_: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Err(Fail::Unsupported);
        }
        let raw = get(&format!("{WEB}/thema/spiegel-tv/"))?;
        let doc = Node::parse(&raw).map_err(|_| Fail::InvalidResponse)?;
        let rows = doc
            .select("[data-block-el=articleTeaser] > article h2 > a")
            .map_err(|_| Fail::InvalidResponse)?;
        let mut seen = BTreeSet::new();
        let books = rows
            .iter()
            .filter_map(|node| card(&node.attr("href")?, &node.attr("title")?, &mut seen))
            .take(128)
            .collect();
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn search(encoded: &str, page: u32) -> Result<BookPage> {
        let raw = get(&format!(
            "{WEB}/services/sitesearch/search?q={encoded}&segments=spon&page_size={PAGE}&page={page}"
        ))?;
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
        playlist(id, &get(&format!("{PLAYER}/v2/media/{id}"))?, links)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        playlist("AbCd1234", &format!(r#"{{"playlist":[{item}]}}"#), &mut links).unwrap();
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
        assert_eq!(rows.iter().map(|t| &t.key).collect::<BTreeSet<_>>().len(), 5);
        assert!(!Spiegel::supports("Other123", true));
    }
}
