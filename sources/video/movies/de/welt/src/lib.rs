// SPDX-License-Identifier: GPL-3.0-or-later
//! WELT Mediathek. Fetch only the publisher's public article and its
//! explicitly provided noscript video. No browser emulation or player JS.
use europe_video::{
    Fail, Programme, Result, Service, Video, decode, format_from_url, get, https, identifier, text,
    video,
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
            book(row["url"].as_str()?, row["headline"].as_str()?, &mut seen)
        })
        .collect();
    Ok(BookPage {
        books,
        has_next_page: offset < 49_950 && u64::from(offset + 50) < total,
    })
}

fn access(raw: &str) -> Option<bool> {
    let doc: Value = decode(raw).ok()?;
    let nodes = doc
        .as_array()
        .or_else(|| doc["@graph"].as_array())
        .map_or(std::slice::from_ref(&doc), Vec::as_slice);
    if nodes.len() > 64 {
        return Some(false);
    }
    let mut free = None;
    for item in nodes {
        if !matches!(
            item["@type"].as_str(),
            Some("VideoObject" | "NewsArticle" | "Article")
        ) {
            continue;
        }
        let value = &item["isAccessibleForFree"];
        if value.is_null() {
            continue;
        }
        if value == true
            || value
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case("true"))
        {
            free = Some(true);
        } else {
            return Some(false);
        }
    }
    free
}

fn rendition(url: &str, mime: &str, index: usize) -> Option<Track> {
    let url = https(url)?;
    let format = match mime.split(';').next()?.trim().to_ascii_lowercase().as_str() {
        "application/x-mpegurl" | "application/vnd.apple.mpegurl" => "hls",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "" => match format_from_url(url)? {
            f @ ("hls" | "mp4" | "webm") => f,
            _ => return None,
        },
        _ => return None,
    };
    video(
        &format!("video-{format}-{index}"),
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
    ["data-drm", "data-license", "data-encrypted", "data-headers", "data-referer"]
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

fn article(path: &str) -> Result<(BookDetails, Vec<Track>)> {
    handle(path)?;
    let key = format!("{WEB}/{path}");
    let body = get(&key)?;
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
    for node in scripts {
        match access(&node.text()) {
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
    let mut seen = BTreeSet::new();
    let mut tracks = vec![];
    // Keep the article's declared files, including a direct src on the
    // noscript player when it has no child source list.
    let sources = select(&video, "source")?;
    let rows = if sources.is_empty() { std::slice::from_ref(&video) } else { &sources[..] };
    for row in rows.iter().take(48) {
        let Some(url) = row.attr("src") else {
            continue;
        };
        if restricted(row) || !seen.insert(url.clone()) {
            continue;
        }
        if let Some(mut track) = rendition(&url, &row.attr("type").unwrap_or_default(), tracks.len()) {
            let dimensions = |attr: &str| {
                row.attr(attr)?.parse::<u32>().ok().filter(|v| (1..=65536).contains(v))
            };
            if let (Some(width), Some(height)) = (dimensions("width"), dimensions("height")) {
                track.width = Some(width);
                track.height = Some(height);
                track.label.push_str(&format!(" · {height}p"));
            }
            tracks.push(track);
        }
    }
    if tracks.is_empty() {
        return Err(Fail::Unavailable);
    }
    let mut captions = BTreeSet::new();
    for row in select(&video, "track[kind=subtitles], track[kind=captions]")?
        .into_iter()
        .take(16)
    {
        let Some(url) = row.attr("src").filter(|v| https(v).is_some()) else {
            continue;
        };
        if restricted(&row) || !seen.insert(url.clone()) {
            continue;
        }
        let Some(kind @ ("vtt" | "srt")) = format_from_url(&url) else {
            continue;
        };
        let lang = row
            .attr("srclang")
            .filter(|s| europe_video::language(s).is_some())
            .unwrap_or_else(|| "und".into());
        let mut key = format!("sub-{lang}-{kind}");
        if !captions.insert(key.clone()) {
            let cc = row.attr("kind").as_deref() == Some("captions");
            key.push_str(if cc { "-cc" } else { "-subtitles" });
        }
        let mut track = subtitle(&key, &lang, kind, url);
        if let Some(label) = row.attr("label").filter(|v| text(v, 96).is_some()) {
            track.label = label;
        }
        tracks.push(track);
    }
    Ok((
        BookDetails {
            key,
            title,
            author: None,
            cover_url: None,
            description,
            status: None,
            genres: vec![],
        },
        tracks,
    ))
}

impl Service for Welt {
    const ID: &'static str = "org.omnira.de.welt";
    const NAME: &'static str = "WELT Mediathek";
    const LANGUAGE: &'static str = "de";
    const DESCRIPTION: &'static str =
        "Frei zugängliche Reportagen, Dokumentationen, Magazine und Gespräche von WELT.";
    const ORIGINS: &'static [&'static str] = &[WEB];
    const PROVIDER: &'static str = "welt";
    const RESOLVER: &'static str = WEB;
    const SECTIONS: &'static [(&'static str, &'static str)] = &[
        ("reportage", "Reportagen"),
        ("dokumentation", "Dokumentationen"),
        ("magazin", "Magazine"),
        ("talk", "Politik-Talkshows"),
    ];
    fn browse(section: &str, page: u32) -> Result<BookPage> {
        if page != 1 || !Self::SECTIONS.iter().any(|(id, _)| *id == section) {
            return Err(Fail::Unsupported);
        }
        let raw = get(&format!("{WEB}/{PREFIX}{section}/"))?;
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
        let books = anchors
            .iter()
            .filter_map(|a| book(&a.attr("href")?, &a.text(), &mut seen))
            .take(128)
            .collect();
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
        for track in rows {
            links.add(track)?;
        }
        Ok(())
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
    fn no_unapproved_transport_or_unrelated_player_candidates() {
        assert!(
            rendition(
                "https://video.test/content.m3u8",
                "application/x-mpegURL",
                0
            )
            .expect("HLS")
            .adaptive
        );
        assert!(
            !rendition("https://video.test/content.mp4", "video/mp4", 1)
                .expect("direct")
                .download
        );
        for (url, mime) in [
            ("http://video.test/content.mp4", "video/mp4"),
            ("https://video.test/locked.mpd", "application/dash+xml"),
            ("https://user@video.test/film.mp4", "video/mp4"),
        ] {
            assert!(rendition(url, mime, 1).is_none());
        }
    }
}
