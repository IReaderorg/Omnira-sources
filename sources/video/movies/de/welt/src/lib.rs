// SPDX-License-Identifier: GPL-3.0-or-later
//! WELT Mediathek. Fetch only the publisher's public article and its
//! explicitly provided noscript video. No browser emulation or player JS.
use europe_video::{
    BroadcastFiles, Fail, Programme, Result, Service, Video, decode, format_from_url, get, https,
    identifier, media_format, text, video,
};
use omnira_source_sdk::{
    content::Track,
    host::{html::Node, utilities},
    protocol::{BookDetails, BookItem, BookPage},
    templates::{
        media::{Edition, subtitle},
        playback::Links,
    },
};
use serde_json::Value;
use std::collections::BTreeSet;

const WEB: &str = "https://www.welt.de";
const PREFIX: &str = "mediathek/";
const ROWS: omnira_source_sdk::capabilities::Feature =
    omnira_source_sdk::capabilities::Feature::new("host.html_rows", 1);
struct Welt;
type Guest = Video<Welt>;
omnira_source_sdk::export_extended_source!(Guest);

// A lossless opaque locator for the same article under /mediathek/.
// Refuse path traversal, query data and non-canonical aliases.
fn handle(path: &str) -> Result<String> {
    let tail = path
        .strip_prefix(PREFIX)
        .and_then(|v| v.strip_suffix(".html"))
        .ok_or(Fail::Permission)?;
    if !tail.contains('/') || tail.contains('.') || !tail.split('/').all(identifier) {
        return Err(Fail::Permission);
    }
    let id = tail.replace('/', ".");
    if !identifier(&id) {
        return Err(Fail::Permission);
    }
    Ok(id)
}
fn selected_path(id: &str) -> Result<String> {
    let path = format!("{PREFIX}{}.html", id.replace('.', "/"));
    if handle(&path)? != id {
        return Err(Fail::Permission);
    }
    Ok(path)
}

fn book(href: &str, name: &str, seen: &mut BTreeSet<String>) -> Option<BookItem> {
    let path = href
        .strip_prefix(WEB)
        .unwrap_or(href)
        .strip_prefix('/')?
        .split(['?', '#'])
        .next()?;
    handle(path).ok()?;
    let title = text(name, 256)?;
    let key = format!("{WEB}/{path}");
    seen.insert(key.clone()).then(|| BookItem {
        key,
        title: title.into(),
        author: None,
        cover_url: None,
    })
}

fn picture(raw: &str) -> Option<String> {
    source_url(raw).filter(|url| url.starts_with("https://www.welt.de/") && !url.contains('?'))
}

fn results(body: &str, offset: u32) -> Result<BookPage> {
    let doc: Value = decode(body)?;
    if doc["offset"] != offset {
        return Err(Fail::Stale);
    }
    let rows = doc["items"].as_array().ok_or(Fail::InvalidResponse)?;
    let total = doc["totalResults"].as_u64().ok_or(Fail::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let books = rows
        .iter()
        .take(50)
        .filter_map(|row| {
            if row["premium"] != false || row["sponsored"] == true || row["productStory"] == true {
                return None;
            }
            let mut item = book(row["url"].as_str()?, row["headline"].as_str()?, &mut seen)?;
            item.cover_url = row["teaserImage"].as_str().and_then(picture);
            Some(item)
        })
        .collect();
    Ok(BookPage {
        books,
        has_next_page: offset < 49_950 && u64::from(offset + 50) < total,
    })
}

fn check_item(
    item: &Value,
    key: &str,
    clock: europe_video::publication::ResponseTime,
    deadline: &mut Option<u64>,
) -> Result<Option<bool>> {
    let article = matches!(item["@type"].as_str(), Some("NewsArticle" | "Article"));
    let main = &item["mainEntityOfPage"];
    for reference in [main, if article { &item["url"] } else { &Value::Null }] {
        if !reference.is_null()
            && reference
                .as_str()
                .or_else(|| reference["@id"].as_str())
                .and_then(|url| url.split(['?', '#']).next())
                != Some(key)
        {
            return Err(Fail::Stale);
        }
    }
    let free = match &item["isAccessibleForFree"] {
        Value::Null => None,
        Value::Bool(true) => Some(true),
        Value::String(raw) if raw.eq_ignore_ascii_case("true") => Some(true),
        _ => return Ok(Some(false)),
    };
    let date = |field: &str| match &item[field] {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s.as_str())),
        _ => Err(Fail::InvalidResponse),
    };
    for end in [
        clock.window(date("availabilityStarts")?, date("availabilityEnds")?)?,
        clock.window(None, date("expires")?)?,
    ]
    .into_iter()
    .flatten()
    {
        *deadline = Some(deadline.map_or(end, |old| old.min(end)));
    }
    Ok(free)
}

fn access(
    raw: &str,
    key: &str,
    clock: europe_video::publication::ResponseTime,
    deadline: &mut Option<u64>,
) -> Result<Option<bool>> {
    let Ok(doc) = decode::<Value>(raw) else {
        return Ok(None);
    };
    let nodes = doc
        .as_array()
        .or_else(|| doc["@graph"].as_array())
        .map_or(std::slice::from_ref(&doc), Vec::as_slice);
    if nodes.len() > 64 {
        return Ok(Some(false));
    }
    let mut free = None;
    for item in nodes {
        if !matches!(
            item["@type"].as_str(),
            Some("VideoObject" | "NewsArticle" | "Article")
        ) {
            continue;
        }
        match check_item(item, key, clock, deadline)? {
            Some(false) => return Ok(Some(false)),
            Some(true) => free = Some(true),
            None => {}
        }
        // Linked clips can narrow the article's permission, never grant one.
        let video = &item["video"];
        let clips = video
            .as_array()
            .map_or(std::slice::from_ref(video), Vec::as_slice);
        if clips.len() > 16 {
            return Err(Fail::InvalidResponse);
        }
        for clip in clips {
            if clip.is_object() && check_item(clip, key, clock, deadline)? == Some(false) {
                return Ok(Some(false));
            }
        }
    }
    Ok(free)
}
fn rendition(url: &str, mime: &str) -> Option<Track> {
    let url = https(url)?;
    let format = media_format(url, mime)?;
    video(
        &format!("video-{format}-0"),
        &format!("WELT · {}", format.to_uppercase()),
        url,
        format,
    )
    .ok()
}

fn select(node: &Node, query: &str) -> Result<Vec<Node>> {
    node.select(query).map_err(|_| Fail::InvalidResponse)
}
fn first(node: &Node, query: &str) -> Result<Option<Node>> {
    node.select_first(query).map_err(|_| Fail::InvalidResponse)
}
fn content(node: &Node, query: &str, limit: usize) -> Result<Option<String>> {
    Ok(first(node, query)?
        .map(|v| v.text().split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| !s.is_empty() && s.len() <= limit))
}

fn restricted(node: &Node) -> bool {
    [
        "data-drm",
        "data-license",
        "data-encrypted",
        "data-headers",
        "data-referer",
    ]
    .iter()
    .any(|attr| node.attr(attr).is_some())
}

fn source_video(doc: &Node) -> Result<Node> {
    let mut blocks = select(doc, ".c-article-page noscript")?;
    if blocks.len() > 16 {
        return Err(Fail::InvalidResponse);
    }
    let mut found = None;
    for block in blocks.drain(..) {
        let mut videos = select(&block, "video")?;
        if videos.is_empty() {
            // Depending on the HTML parser's scripting flag, noscript can
            // instead contain escaped HTML. Parse it once, without executing.
            let body = block.text();
            if body.len() > 128 * 1024 {
                continue;
            }
            // The host serializes the noscript fragment once before returning
            // it. Decode that layer only, without evaluating page scripts.
            let markup = if body.contains("&lt;video") && !body.contains("<video") {
                utilities::entities(&body).map_err(|_| Fail::InvalidResponse)?
            } else {
                body
            };
            if !markup.contains("<video") {
                continue;
            }
            let fragment = Node::parse(&markup).map_err(|_| Fail::InvalidResponse)?;
            videos = select(&fragment, "video")?;
        }
        for video in videos {
            if found.is_some() || restricted(&video) {
                return Err(Fail::Permission);
            }
            found = Some(video);
        }
    }
    found.ok_or(Fail::Unavailable)
}

fn media_path(url: &str) -> &str {
    url.trim().split(['?', '#']).next().unwrap_or_default()
}

fn source_url(raw: &str) -> Option<String> {
    if raw.starts_with('/') && !raw.starts_with("//") {
        let url = format!("{WEB}{raw}");
        https(&url)?;
        return Some(url);
    }
    https(raw).map(str::to_owned)
}

fn source_attr(row: &Node) -> Option<String> {
    row.attr("src").or_else(|| row.attr("data-src"))
}

fn public_source(row: &Node) -> Option<Track> {
    if restricted(row) {
        return None;
    }
    let url = source_url(&source_attr(row)?)?;
    let mut track = rendition(&url, &row.attr("type").unwrap_or_default())?;
    if let Some(lang) = row
        .attr("srclang")
        .filter(|s| europe_video::language(s).is_some())
    {
        track.label.push_str(&format!(" · {lang}"));
        track.language = Some(lang);
    }
    let dimension = |name: &str| {
        row.attr(name)?
            .parse::<u32>()
            .ok()
            .filter(|v| (1..=65536).contains(v))
    };
    track.height = dimension("height");
    track.width = dimension("width");
    if let Some(height) = track.height {
        track.label.push_str(&format!(" · {height}p"));
    }
    Some(track)
}

fn player_files(
    deadline: Option<u64>,
    sources: impl Iterator<Item = Track>,
    fallback: impl FnOnce() -> Option<Track>,
) -> Result<BroadcastFiles> {
    let mut files = BroadcastFiles::until(deadline);
    let mut count = 0;
    for track in sources.take(128) {
        let quality = track.height.map(|h| h.to_string());
        if files.offer_variant(track, None, quality.as_deref()) {
            count += 1;
            if count == 48 {
                break;
            }
        }
    }
    if !files.has_video()
        && let Some(track) = fallback()
    {
        files.offer(track, None);
    }
    if !files.has_video() {
        return Err(Fail::Unavailable);
    }
    Ok(files)
}

fn article(path: &str) -> Result<(BookDetails, BroadcastFiles)> {
    handle(path)?;
    let key = format!("{WEB}/{path}");
    let (body, clock) = europe_video::get_timed(&key)?;
    let doc = Node::parse(&body).map_err(|_| Fail::InvalidResponse)?;
    if let Some(canonical) = first(&doc, "link[rel=canonical]")?.and_then(|n| n.attr("href"))
        && canonical.split(['?', '#']).next() != Some(key.as_str())
    {
        return Err(Fail::Stale);
    }
    if first(
        &doc,
        ".c-article-page[data-premium=true], .c-article-page [data-paywall=true]",
    )?
    .is_some()
    {
        return Err(Fail::Subscription);
    }
    let scripts = select(&doc, "script[type='application/ld+json']")?;
    if scripts.len() > 32 {
        return Err(Fail::InvalidResponse);
    }
    let mut allowed = false;
    let mut deadline = None;
    for node in scripts {
        match access(&node.text(), &key, clock, &mut deadline)? {
            Some(false) => return Err(Fail::Subscription),
            Some(true) => allowed = true,
            None => {}
        }
    }
    if !allowed {
        return Err(Fail::Permission);
    }
    let root = first(&doc, ".c-article-page")?.ok_or(Fail::Unavailable)?;
    let title = content(&root, ".c-article-header h2", 256)?.ok_or(Fail::InvalidResponse)?;
    let description = content(
        &root,
        ".c-article-page__intro, .c-rich-text-renderer",
        16_384,
    )?;
    let video = source_video(&doc)?;
    // A player-level src belongs to this exact, authorized noscript player.
    // Use it only when no usable child was published for that player.
    let sources = select(&video, "source")?;
    if sources.len() > 128 {
        return Err(Fail::InvalidResponse);
    }
    let captions = select(&video, "track[kind=subtitles], track[kind=captions]")?;
    if captions.len() > 64 {
        return Err(Fail::InvalidResponse);
    }
    let denied: BTreeSet<_> = sources
        .iter()
        .chain(&captions)
        .filter(|row| restricted(row))
        .flat_map(|row| {
            [row.attr("src"), row.attr("data-src")]
                .into_iter()
                .flatten()
        })
        .filter_map(|url| source_url(&url))
        .map(|url| media_path(&url).to_owned())
        .collect();
    let eligible = |row: &Node| {
        let track = public_source(row)?;
        let path = media_path(track.url.as_deref()?);
        (!denied.contains(path)).then_some(track)
    };
    let mut tracks = player_files(deadline, sources.iter().filter_map(&eligible), || {
        eligible(&video)
    })?;
    for row in captions {
        let Some(url) = source_attr(&row).and_then(|v| source_url(&v)) else {
            continue;
        };
        if restricted(&row) || denied.contains(media_path(&url)) {
            continue;
        }
        let Some(kind @ ("vtt" | "srt")) = format_from_url(&url) else {
            continue;
        };
        let lang = row
            .attr("srclang")
            .filter(|s| europe_video::language(s).is_some())
            .unwrap_or_else(|| "und".into());
        let key = format!("sub-{lang}-{kind}");
        let mut track = subtitle(&key, &lang, kind, url);
        if let Some(label) = row.attr("label").filter(|v| text(v, 96).is_some()) {
            track.label = label;
        }
        if row.attr("kind").as_deref() == Some("captions") {
            track.label.push_str(" · CC");
        }
        tracks.offer_variant(track, None, row.attr("kind").as_deref());
    }
    Ok((
        BookDetails {
            key,
            title,
            author: None,
            cover_url: match video.attr("poster").as_deref().and_then(picture) {
                Some(url) => Some(url),
                None => first(&doc, "head meta[property='og:image']")?
                    .and_then(|meta| meta.attr("content"))
                    .as_deref()
                    .and_then(picture),
            },
            description,
            status: None,
            genres: vec![],
        },
        tracks,
    ))
}

impl Service for Welt {
    const VERSION: u32 = 6;
    const ID: &'static str = "org.omnira.de.welt";
    const NAME: &'static str = "WELT Mediathek";
    const LANGUAGE: &'static str = "de";
    const DESCRIPTION: &'static str =
        "Frei zugängliche Reportagen, Dokumentationen, Magazine und Gespräche von WELT.";
    const ORIGINS: &'static [&'static str] = &[WEB];
    const OPTIONAL_FEATURES: &'static [omnira_source_sdk::capabilities::Feature] =
        &[ROWS, europe_video::publication::TIME_UTILITY];
    const PROVIDER: &'static str = "welt";
    const RESOLVER: &'static str = WEB;
    const SECTIONS: &'static [(&'static str, &'static str)] = &[
        ("reportage", "Reportagen"),
        ("dokumentation", "Dokumentationen"),
        ("magazin", "Magazine"),
        ("talk", "Politik-Talkshows"),
    ];
    fn supports(id: &str, series: bool) -> bool {
        !series && selected_path(id).is_ok()
    }
    fn browse(section: &str, page: u32) -> Result<BookPage> {
        if page != 1 || !Self::SECTIONS.iter().any(|(id, _)| *id == section) {
            return Err(Fail::Unsupported);
        }
        let raw = get(&format!("{WEB}/{PREFIX}{section}/"))?;
        // Parse the listing once. Per-article node queries are too costly
        // for a full Mediathek section on the interpreter.
        let books =
            if ROWS.supported() {
                const HEADLINE: &str = "h3.c-teaser__headline a.c-teaser__headline-link, h4 a";
                let rows = utilities::html_rows(
                &raw,
                concat!(
                    "section.c-stage article:not([data-premium=true]):not([data-external=true]), ",
                    "article.c-teaser:not([data-premium=true]):not([data-external=true])",
                ),
                &[(HEADLINE,"href"),(HEADLINE,""),("picture img","data-src"),("picture img","src")],
                256,
            ).map_err(|_| Fail::InvalidResponse)?;
                let mut seen = BTreeSet::new();
                rows.iter()
                    .filter_map(|row| {
                        let mut item =
                            book(row.first()?.as_deref()?, row.get(1)?.as_deref()?, &mut seen)?;
                        item.cover_url = row.iter().skip(2).flatten().find_map(|url| picture(url));
                        Some(item)
                    })
                    .take(128)
                    .collect()
            } else {
                let node = Node::parse(&raw).map_err(|_| Fail::InvalidResponse)?;
                let anchors = select(
                    &node,
                    concat!(
                        "section.c-stage article:not([data-premium=true]) h4 a, ",
                        "article.c-teaser:not([data-premium=true]):not([data-external=true]) ",
                        "h3.c-teaser__headline a.c-teaser__headline-link",
                    ),
                )?;
                let mut seen = BTreeSet::new();
                anchors
                    .iter()
                    .filter_map(|a| book(&a.attr("href")?, &a.text(), &mut seen))
                    .take(128)
                    .collect()
            };
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn search(query: &str, page: u32) -> Result<BookPage> {
        if matches!(query, "." | "..") || query.contains("%2F") || query.contains("%5C") {
            return Err(Fail::InvalidResponse);
        }
        let offset = (page - 1) * 50;
        let body = get(&format!(
            "{WEB}/api/search/{query}?offset={offset}&section=mediathek"
        ))?;
        results(&body, offset)
    }
    fn edition(path: &str) -> Result<Edition<'static>> {
        handle(path)?;
        Ok(Edition::movie())
    }
    fn details(path: &str) -> Result<BookDetails> {
        Ok(article(path)?.0)
    }
    fn programmes(path: &str) -> Result<Vec<Programme>> {
        let id = handle(path)?;
        let (details, _) = article(path)?;
        Ok(vec![Programme::single(&id, &details.title)])
    }
    fn selected(id: &str, series: bool, links: &mut Links) -> Result<()> {
        if series {
            return Err(Fail::Permission);
        }
        let (_, rows) = article(&selected_path(id)?)?;
        rows.publish(links)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PATH: &str = "mediathek/reportage/video123456/Ein-Bericht.html";
    #[test]
    fn search_excludes_paid_items_and_uses_the_real_offset() {
        let body = r#"{"offset":50,"totalResults":101,"items":[
            {"headline":"A","url":"https://www.welt.de/mediathek/reportage/video123456/Ein-Bericht.html","premium":false},
            {"headline":"B","url":"https://www.welt.de/mediathek/reportage/video987654/Beitrag.html","premium":true},
            {"headline":"C","url":"https://other.test/mediathek/magazin/video123/Andere.html","premium":false},
            {"headline":"D","url":"/mediathek/dokumentation/video555/Beispiel.html"}
        ]}"#;
        let result = results(body, 50).expect("search");
        assert_eq!(result.books.len(), 1);
        assert!(result.has_next_page);
        assert!(matches!(results(body, 0), Err(Fail::Stale)));
        let id = handle(PATH).expect("valid path");
        assert_eq!(selected_path(&id).expect("same page"), PATH);
        for path in [
            "../../reportage/video1/page.html",
            "mediathek/reportage/video1/page.html?token=x",
            "mediathek//other.html",
            "mediathek/user/../file.html",
            "api/search/foo.html",
        ] {
            assert!(handle(path).is_err());
        }
    }
    #[test]
    fn access_evidence_must_refer_to_the_primary_video_or_article() {
        let key = format!("{WEB}/{PATH}");
        let access = |body| {
            super::access(body, &key, Default::default(), &mut None)
                .expect("access on the selected page")
        };
        for row in [
            r#"{"@type":"VideoObject","isAccessibleForFree":true}"#,
            r#"{"@graph":[{"@type":"NewsArticle","isAccessibleForFree":"True"}]}"#,
        ] {
            assert_eq!(access(row), Some(true));
        }
        for row in [
            r#"{"@type":"Article","isAccessibleForFree":false}"#,
            r#"[{"@type":"VideoObject","isAccessibleForFree":true},{"@type":"NewsArticle","isAccessibleForFree":false}]"#,
        ] {
            assert_eq!(access(row), Some(false));
        }
        assert_eq!(
            access(r#"{"@type":"ImageObject","isAccessibleForFree":true}"#),
            None
        );
    }
    #[test]
    fn a_different_article_does_not_make_this_one_free() {
        let foreign = r#"{"@type":"NewsArticle","isAccessibleForFree":true,"mainEntityOfPage":{"@id":"https://www.welt.de/other.html"}}"#;
        assert!(matches!(
            access(
                foreign,
                &format!("{WEB}/{PATH}"),
                Default::default(),
                &mut None
            ),
            Err(Fail::Stale)
        ));
        assert_eq!(
            source_url("/a.mp4").as_deref(),
            Some("https://www.welt.de/a.mp4")
        );
        for path in [
            "//other.example.org/a.mp4",
            "/x/../a.mp4",
            "/foo/%2e%2e/a.mp4",
            "http://www.welt.de/a.mp4",
        ] {
            assert!(source_url(path).is_none());
        }
    }
    #[test]
    fn no_unapproved_transport_or_unrelated_player_candidates() {
        assert!(
            rendition("https://video.test/content.m3u8", "application/x-mpegURL",)
                .expect("HLS")
                .adaptive
        );
        assert!(
            !rendition("https://video.test/content.mp4", "video/mp4")
                .expect("direct")
                .download
        );
        for (url, mime) in [
            ("http://video.test/content.mp4", "video/mp4"),
            ("https://video.test/locked.mpd", "application/dash+xml"),
            ("https://user@video.test/film.mp4", "video/mp4"),
        ] {
            assert!(rendition(url, mime).is_none());
        }
    }

    #[test]
    fn direct_player_source_follows_unusable_children_only() {
        let children = [
            ("https://cdn.test/video.mp4", "text/html"),
            ("https://cdn.test/film.mpd", "video/mp4"),
        ];
        let mut links = Links::default();
        player_files(
            None,
            children
                .into_iter()
                .filter_map(|(url, mime)| rendition(url, mime)),
            || rendition("https://cdn.test/video.mp4", ""),
        )
        .unwrap()
        .publish(&mut links)
        .unwrap();
        let tracks = links.segment(Edition::movie(), "video").unwrap().tracks;
        assert_eq!(tracks[0].key, "video-mp4-0");
        let children = ["https://cdn.test/a.mp4", "https://cdn.test/b.mp4"];
        let mut links = Links::default();
        player_files(
            None,
            children.into_iter().filter_map(|url| rendition(url, "")),
            || panic!("no fallback for a playable player"),
        )
        .unwrap()
        .publish(&mut links)
        .unwrap();
        let tracks = links.segment(Edition::movie(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 2);
        assert_ne!(tracks[0].key, tracks[1].key);
        assert!(!Welt::supports("invalid", false));
        assert_eq!(
            media_path("https://cdn.test/movie.mp4?variant=2"),
            media_path("https://cdn.test/movie.mp4?variant=1")
        );
    }
}
