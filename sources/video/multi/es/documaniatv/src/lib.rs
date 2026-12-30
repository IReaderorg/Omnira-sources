// SPDX-License-Identifier: GPL-3.0-or-later
//! Two anonymous requests for an explicitly selected documentary. The
//! episode page must still identify the same video before the JSON lookup.
use europe_video::{Fail, decode, https, identifier, text};
use omnira_cloud_video::renditions;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    host::http,
    protocol::{BookDetails, BookPage, HostHttpRequest},
    simple::encode_query_component,
    templates::playback::Links,
};
use serde_json::Value;
use std::collections::BTreeSet;

struct Docu;
type DocumaniaTv = Guest<Hosted<Docu>, 3>;
omnira_source_sdk::export_extended_source!(DocumaniaTv);

fn video_id(path: &str) -> Option<&str> {
    let file = web::route(path).ok()?.rsplit('/').next()?;
    let (prefix, code) = file
        .strip_suffix(".html")
        .unwrap_or(file)
        .rsplit_once("video_")?;
    if prefix.contains("video_") || !identifier(code) || code.contains('.') || code.len() > 64 {
        return None;
    }
    Some(code)
}

fn series(path: &str) -> bool {
    path.starts_with("documentales/") && !path.contains("video_") && web::route(path).is_ok()
}

fn metadata<'a>(path: &str, html: &'a str) -> Result<&'a str> {
    let id = video_id(path).ok_or(Fail::Permission)?;
    let mut found = None;
    for part in html.split("<script").skip(1).take(128) {
        let Some((_, body)) = part.split_once('>') else {
            continue;
        };
        let Some((body, _)) = body.split_once("</script>") else {
            continue;
        };
        if !body.contains("pm_video_data") || !body.contains("uniq_id:") {
            continue;
        }
        if body.len() > 128 * 1024
            || found.replace(body).is_some()
            || body.matches("uniq_id:").count() != 1
        {
            return Err(Fail::InvalidResponse);
        }
        let (key, tail) = body.split_once("uniq_id:").ok_or(Fail::InvalidResponse)?;
        if !key.contains("pm_video_data")
            || key.ends_with(|c: char| c == '_' || c.is_ascii_alphanumeric())
        {
            return Err(Fail::InvalidResponse);
        }
        let echoed = tail
            .trim_start()
            .strip_prefix('"')
            .and_then(|s| s.split_once('"'))
            .map(|p| p.0);
        if echoed != Some(id) {
            return Err(Fail::Stale);
        }
    }
    found.ok_or(Fail::Unavailable)
}

fn public_row(row: &Value) -> bool {
    row.is_object()
        && renditions::direct(row)
        && ![
            "paid",
            "restricted",
            "premium",
            "requiresLogin",
            "blocked",
            "encrypted",
            "adult",
            "private",
            "protected",
            "locked",
            "explicit",
        ]
        .into_iter()
        .any(|key| !matches!(row.get(key), None | Some(Value::Null | Value::Bool(false))))
}

fn address(row: &Value, names: &[&str]) -> Option<String> {
    let mut chosen = None;
    for name in names {
        let value = &row[*name];
        if value.is_null() {
            continue;
        }
        let url = web::direct_url(Docu::BASE, value.as_str()?)?;
        https(&url)?;
        if chosen.as_ref().is_some_and(|prior| prior != &url) {
            return None;
        }
        chosen = Some(url);
    }
    chosen
}

fn bound_to(row: &Value, expected: &str) -> bool {
    ["uniq_id", "video_id"]
        .into_iter()
        .all(|key| row.get(key).is_none_or(|v| v == expected))
}

fn captions(row: &Value, expected: &str) -> Vec<Value> {
    row["subtitles"]
        .as_array()
        .into_iter()
        .flatten()
        .take(32)
        .filter_map(|entry| {
            if !public_row(entry)
                || !bound_to(entry, expected)
                || entry.get("server").is_some_and(|v| v != Docu::NAME)
                || (!entry["lang"].is_null()
                    && !entry["srclang"].is_null()
                    && entry["lang"] != entry["srclang"])
            {
                return None;
            }
            let url = address(entry, &["src", "file", "url"])?;
            let mut sub = entry.clone();
            sub["url"] = url.into();
            sub["server"] = Docu::NAME.into();
            if sub["lang"].is_null() && !entry["srclang"].is_null() {
                sub["lang"] = entry["srclang"].clone();
            }
            Some(sub)
        })
        .collect()
}

fn candidate(row: &Value) -> Option<Value> {
    if !public_row(row) {
        return None;
    }
    let url = address(row, &["src", "file"])?;
    if !row["url"].is_null() && address(row, &["url"])? != url {
        return None;
    }
    let mut stream = row.clone();
    stream["url"] = url.into();
    stream["server"] = Docu::NAME.into();
    // Do not let an unfiltered nested caption go through the common
    // callback collector. Reattach only entries bound to this video.
    stream.as_object_mut()?.remove("subtitles");
    Some(stream)
}

fn direct(body: &str, expected: &str, links: &mut Links) -> Result<()> {
    if body.len() > 256 * 1024 {
        return Err(Fail::InvalidResponse);
    }
    let json: Value = decode(body)?;
    let mut tracks = Vec::new();
    if json.is_object() {
        if !public_row(&json) {
            return Err(Fail::Permission);
        }
        if !bound_to(&json, expected) {
            return Err(Fail::Stale);
        }
        if let Some(track) = candidate(&json) {
            tracks.push(track);
        }
    }
    let shared = captions(&json, expected);
    if let Some(group) = json.as_array().or_else(|| json["sources"].as_array()) {
        if group.len() > 32 {
            return Err(Fail::InvalidResponse);
        }
        for row in group {
            if !bound_to(row, expected) {
                continue;
            }
            if let Some(mut track) = candidate(row) {
                track["subtitles"] = Value::Array(captions(row, expected));
                tracks.push(track);
            }
        }
    }
    renditions::proposals(&tracks, &shared, links)
}

fn cards(body: &str, selector: &str, fields: &[web::Field], paged: bool) -> Result<BookPage> {
    let next = paged && !rows(body, "ul.pagination li.active + li a, a[rel=next], ul.pagination.pagination-arrows li:last-child a",
        &[("", "href")], 32)?.is_empty();
    web::catalog::<Docu>(body, selector, fields, next)
}

impl Web for Docu {
    const ID: &'static str = "org.omnira.es.documaniatv";
    const KEY: &'static str = "documaniatv";
    const NAME: &'static str = "DocumaniaTV";
    const LANG: &'static str = "es";
    const BASE: &'static str = "https://www.documaniatv.com";
    const INFO: &'static str =
        "Documentales, novedades y series. Solo archivos públicos seleccionados.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Novedades"),
        ("top", "Más vistos"),
        ("series", "Series"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let path = match (section, n) {
            ("top", 1) => "top-documentales.html".into(),
            ("top", _) => return Ok(web::empty()),
            ("series", _) => format!("top-series-documentales-{n}.html"),
            ("latest", 1) => "documentales-nuevos.html".into(),
            ("latest", _) => format!("documentales-nuevos.html?&page={n}"),
            _ => return Err(Fail::Unsupported),
        };
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        if section == "series" {
            return cards(
                &body,
                "a[href*='/documentales/']",
                &[
                    ("", "href"),
                    ("h3", ""),
                    (".pm-video-thumb img", "src"),
                    ("", "title"),
                    (".pm-video-thumb img", "data-src"),
                ],
                true,
            );
        }
        cards(
            &body,
            ".pm-video-thumb",
            &[
                ("a", "href"),
                ("a", "title"),
                ("img", "src"),
                ("img", "alt"),
                ("img", "data-src"),
                ("a", ""),
            ],
            section != "top",
        )
    }

    fn search(term: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let query = encode_query_component(term).replace("%20", "+");
        let body = search_form(
            &format!("{}/ajax_search.php", Self::BASE),
            format!("queryString={query}"),
        )?;
        let mut page = web::empty();
        let mut seen = BTreeSet::new();
        for row in rows(
            &body,
            "li",
            &[("a", "href"), ("a", ""), ("", "data-video-id")],
            256,
        )? {
            let Some(path) = field(&row, 0).and_then(web::path::<Self>) else {
                continue;
            };
            let Some(id) = video_id(path) else { continue };
            let Some(title) = field(&row, 1) else {
                continue;
            };
            let thumb = field(&row, 2).unwrap_or(id);
            let poster = (identifier(thumb) && !thumb.contains('.') && thumb.len() <= 64)
                .then(|| format!("{}/uploads/thumbs/{thumb}-1.webp", Self::BASE));
            if let Some(book) = web::item::<Self>(path, title, poster.as_deref())
                && seen.insert(id.to_owned())
            {
                page.books.push(book);
            }
        }
        Ok(page)
    }

    fn kind(path: &str) -> Result<&'static str> {
        if video_id(path).is_some() {
            return Ok("movie");
        }
        if series(path) {
            return Ok("series");
        }
        Err(Fail::Permission)
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        if series(path) {
            return web::info::<Self>(
                path,
                html,
                &[("h1", ""), (".pm-video-description", ""), ("img", "src")],
                None,
            );
        }
        let info = metadata(path, html)?;
        let page = rows(
            html,
            "html",
            &[
                ("h1 span", ""),
                ("div.pm-video-description", ""),
                ("img[data-video_thumb_url]", "src"),
                ("div.pm-video-thumb img", "src"),
            ],
            1,
        )?;
        let row = page.first().ok_or(Fail::InvalidResponse)?;
        let title = field(row, 0)
            .or_else(|| {
                info.split_once("title:")?
                    .1
                    .trim_start()
                    .strip_prefix('\'')?
                    .split_once('\'')
                    .map(|p| p.0)
                    .filter(|t| !t.contains('\\'))
            })
            .ok_or(Fail::InvalidResponse)?;
        let item = web::item::<Self>(path, title, field(row, 2).or_else(|| field(row, 3)))
            .ok_or(Fail::InvalidResponse)?;
        let genre = info
            .split_once("category_str:")
            .and_then(|p| p.1.trim_start().strip_prefix('"'))
            .and_then(|v| v.split_once('"'))
            .and_then(|p| text(p.0, 96));
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: None,
            cover_url: item.cover_url,
            status: None,
            description: field(row, 1).and_then(|v| text(v, 8192)).map(str::to_owned),
            genres: genre.into_iter().map(str::to_owned).collect(),
        })
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        if !series(path) {
            return web::film::<Self>(path, &Self::details(path, body)?.title);
        }
        let mut seen = BTreeSet::new();
        let mut result = Vec::new();
        for row in rows(body, "h3 a[href*='video_']", &[("", "href"), ("", "")], 512)?
            .into_iter()
            .rev()
        {
            let Some(path) = field(&row, 0).and_then(web::path::<Self>) else {
                continue;
            };
            let Some(id) = video_id(path) else { continue };
            let n = result.len() as u32 + 1;
            let fallback = format!("Episodio {n}");
            let title = field(&row, 1).unwrap_or(&fallback);
            if let Some(ep) = web::episode::<Self>(path, title, Some(n))
                && seen.insert(id.to_owned())
            {
                result.push(ep);
            }
        }
        if result.is_empty() {
            return Err(Fail::Unavailable);
        }
        Ok(result)
    }
    fn playable(path: &str) -> bool {
        video_id(path).is_some()
    }
    fn resolve(page: &str, body: &str, links: &mut Links) -> Result<()> {
        let path = web::path::<Self>(page).ok_or(Fail::Permission)?;
        let id = video_id(path).ok_or(Fail::Permission)?;
        let blocked =
            ":is(.locked,.premium,[data-locked],[data-premium],[data-drm],[data-license])";
        for row in rows(
            body,
            &format!("{blocked} script,script{blocked}"),
            &[("", "")],
            128,
        )? {
            if field(&row, 0).is_some_and(|code| code.contains("pm_video_data")) {
                return Err(Fail::Permission);
            }
        }
        metadata(path, body)?;
        let result = web::fetch::<Self>(&format!("{}/json/{id}", Self::BASE))?;
        direct(&result, id, links)
    }
}

fn search_form(url: &str, fields: String) -> Result<String> {
    let mut request = HostHttpRequest::post(url, fields);
    request.allow_redirects = false;
    request.use_cookies = false;
    request.headers.insert(
        "Content-Type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    let response = http::request(&request).map_err(|e| match e.as_str() {
        "source.permission" => Fail::Permission,
        "source.rate_limited" => Fail::RateLimited,
        "source.verification" => Fail::Verification,
        "source.authentication" => Fail::Authentication,
        _ => Fail::Network,
    })?;
    if response.final_url != url {
        return Err(Fail::Permission);
    }
    if response
        .headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("cf-mitigated") && v.eq_ignore_ascii_case("challenge"))
        || response
            .body
            .contains("challenges.cloudflare.com/turnstile")
        || response.body.contains("<title>Just a moment...</title>")
    {
        return Err(Fail::Verification);
    }
    match response.status {
        200 if (1..=2_097_152).contains(&response.body.len()) => Ok(response.body),
        200 => Err(Fail::InvalidResponse),
        401 => Err(Fail::Authentication),
        402 => Err(Fail::Subscription),
        300..=399 | 403 => Err(Fail::Permission),
        404 | 410 => Err(Fail::Removed),
        429 => Err(Fail::RateLimited),
        451 => Err(Fail::Region),
        _ => Err(Fail::Unavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_video_page_echo_before_json() {
        let data = r#"<script>var pm_video_data = {uniq_id: "id7", title:'Sea'};</script>"#;
        assert!(metadata("sea_video_id7.html", data).is_ok());
        assert!(matches!(
            metadata("sea_video_id8.html", data),
            Err(Fail::Stale)
        ));
        assert!(metadata("sea_video_id7.html", &data.repeat(2)).is_err());
        assert!(!series("documentales/sea_video_id7.html"));
        assert!(video_id("video_id7.html?ref=abc").is_none());
    }

    #[test]
    fn retain_only_the_selected_documentarys_public_sidecars() {
        let raw = r#"{"uniq_id":"item7","sources":[
            {"src":"https://edge.example.org/main.mp4","height":720},
            {"src":"https://edge.example.org/one.mp4","file":"https://edge.example.org/two.mp4"}
        ],"subtitles":[
            {"src":"https://edge.example.org/main.vtt","srclang":"es"},
            {"url":"https://edge.example.org/new.vtt","lang":"en","uniq_id":"item8"},
            {"url":"https://edge.example.org/sub.vtt","lang":"fr","paid":true}
        ]}"#;
        let mut links = Links::default();
        direct(raw, "item7", &mut links).expect("matching documentary and public caption");
        let result = links
            .segment(
                omnira_source_sdk::templates::media::Edition::movie(),
                "main",
            )
            .expect("documentary segment with its eligible caption");
        assert_eq!(result.tracks.len(), 2);
        assert_eq!(result.tracks[1].language.as_deref(), Some("es"));
    }

    #[test]
    fn no_referer_or_protected_reply_is_promoted() {
        for field in ["headers", "drm", "license", "premium", "adult", "encrypted"] {
            let mut row = serde_json::json!({"src":"https://edge.example.org/movie.mp4"});
            row[field] = true.into();
            assert!(candidate(&row).is_none());
        }
    }
}
