// SPDX-License-Identifier: GPL-3.0-only
mod playlist;

use europe_video::{Fail, decode, text};
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web, rows},
};
use omnira_source_sdk::{
    host::http,
    protocol::{BookDetails, BookPage, HostHttpRequest},
    simple::encode_query_component,
    templates::playback::Links,
};
use serde_json::Value;

struct Bamboo;
type BambooUa = Guest<Hosted<Bamboo>, 5>;
omnira_source_sdk::export_extended_source!(BambooUa);

fn article(path: &str) -> Option<&'static str> {
    let (category, file) = web::route(path).ok()?.split_once('/')?;
    let slug = file.strip_suffix(".html")?;
    if slug.is_empty() || slug.contains('/') {
        return None;
    }
    match category {
        "cinema" => Some("movie"),
        "anime" => Some("anime"),
        "dorama" | "lakorn" | "tv-show" => Some("series"),
        _ => None,
    }
}

// The episode coordinate is local to the selection handle. It is never a URL.
fn selection(target: &str) -> Option<(&str, u32)> {
    let (prefix, path) = target.split_once('/')?;
    let n = prefix.strip_prefix("ep-")?.parse::<u32>().ok()?;
    if n > 999_999 || prefix != format!("ep-{n}") || (n == 0) != (article(path)? == "movie") {
        return None;
    }
    Some((path, n))
}

fn page(body: &str, page: Option<(&str, u32)>) -> Result<BookPage> {
    let more = if let Some((section, n)) = page {
        let target = format!("/{section}/page/{}", n + 1);
        rows(body, "a[href*='/page/']", &[("", "href")], 128)?
            .iter()
            .filter_map(|r| web::field(r, 0))
            .any(|href| {
                href.strip_prefix(Bamboo::BASE)
                    .unwrap_or(href)
                    .trim_end_matches('/')
                    == target
            })
    } else {
        false
    };
    web::catalog::<Bamboo>(
        body,
        "article.swiper-slide",
        &[
            ("a.link-title", "href"),
            ("h2.label-3", ""),
            ("div.poster img", "src"),
        ],
        more,
    )
}

fn summary(html: &str) -> Result<&str> {
    html.split("<script")
        .skip(1)
        .take(128)
        .filter_map(|tag| tag.split_once('>'))
        .filter(|(attrs, _)| attrs.contains("application/ld+json"))
        .filter_map(|(_, rest)| rest.split_once("</script>"))
        .map(|(body, _)| body)
        .find(|s| s.contains("\"@graph\"") && s.len() <= 128 * 1024)
        .ok_or(Fail::InvalidResponse)
}

fn verify(path: &str, html: &str) -> Result<()> {
    // A standalone public playlist can have no metadata tags at all.
    if !html
        .as_bytes()
        .windows(5)
        .any(|v| v.eq_ignore_ascii_case(b"<link"))
    {
        return Ok(());
    }
    for row in rows(html, "link[rel~=canonical]", &[("", "href")], 4)? {
        if web::field(&row, 0)
            .and_then(web::path::<Bamboo>)
            .map(|v| v.trim_end_matches('/'))
            != Some(path.trim_end_matches('/'))
        {
            return Err(Fail::Stale);
        }
    }
    Ok(())
}

impl Web for Bamboo {
    const ID: &'static str = "org.omnira.uk.bambooua";
    const KEY: &'static str = "bambooua";
    const NAME: &'static str = "BambooUA";
    const LANG: &'static str = "uk";
    const BASE: &'static str = "https://bambooua.com";
    const INFO: &'static str =
        "Україномовні дорами, фільми та аніме з відкритим списком відтворення.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("cinema", "Фільми"),
        ("dorama", "Дорами"),
        ("anime", "Аніме"),
        ("lakorn", "Лакорн"),
        ("voice", "Озвучення"),
        ("tv-show", "ТВ-шоу"),
        ("done", "Завершені"),
        ("bl", "Світ ЛГБТ"),
        ("now", "Поточні"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let part = if section == "bl" { "zhanr/bl" } else { section };
        let body = web::fetch::<Self>(&format!("{}/{part}/page/{n}", Self::BASE))?;
        page(&body, Some((part, n)))
    }

    fn search(term: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let query = encode_query_component(term).replace("%20", "+");
        let body = search_form(
            &format!("{}/", Self::BASE),
            format!("do=search&subaction=search&story={query}"),
        )?;
        page(&body, None)
    }

    fn kind(path: &str) -> Result<&'static str> {
        article(path).ok_or(Fail::Permission)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        verify(path, body)?;
        let json: Value = decode(summary(body)?)?;
        let data = &json["@graph"][0];
        let name = data["name"]
            .as_str()
            .and_then(|v| text(v, 512))
            .ok_or(Fail::InvalidResponse)?;
        if let Some(id) = data["mainEntityOfPage"]["@id"].as_str()
            && web::path::<Self>(id) != Some(path)
        {
            return Err(Fail::Stale);
        }
        let images = rows(
            body,
            "html",
            &[
                ("meta[property='og:image']", "content"),
                ("div.poster img", "src"),
            ],
            1,
        )?;
        let image = images
            .first()
            .and_then(|row| web::field(row, 0).or_else(|| web::field(row, 1)));
        let item = web::item::<Self>(path, name, image).ok_or(Fail::InvalidResponse)?;
        let tags = rows(body, "span.full_cat a", &[("", "")], 64)?;
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: None,
            status: None,
            cover_url: item.cover_url,
            description: data["description"]
                .as_str()
                .and_then(|s| text(s, 8192))
                .map(str::to_owned),
            genres: tags
                .iter()
                .filter_map(|row| text(web::field(row, 0)?, 96).map(str::to_owned))
                .collect(),
        })
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        verify(path, body)?;
        let movie = Self::kind(path)? == "movie";
        let mut entries = Vec::new();
        for (n, group) in playlist::read(body, movie, None)? {
            let title = if movie {
                Self::details(path, body)?.title
            } else {
                group.title
            };
            let id = format!("ep-{n}/{path}");
            entries.push(
                web::episode::<Self>(&id, &title, (!movie).then_some(n))
                    .ok_or(Fail::InvalidResponse)?,
            );
        }
        Ok(entries)
    }

    fn playable(path: &str) -> bool {
        selection(path).is_some()
    }

    fn load(target: &str, links: &mut Links) -> Result<()> {
        let (path, number) = selection(target).ok_or(Fail::Permission)?;
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        verify(path, &body)?;
        let mut groups = playlist::read(&body, number == 0, Some(number))?;
        let selected = groups.remove(&number).ok_or(Fail::Stale)?;
        for track in selected.videos.into_values() {
            links.add(track)?;
        }
        Ok(())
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
    use omnira_source_sdk::content::Request;

    #[test]
    fn indexed_episode_uses_the_existing_bambooua_playback_handle() {
        let request = Request {
            work_key: "dorama/21-sky.html".into(),
            ..Default::default()
        };
        let body = r#"<script>const playlist = [{"title":"Озвучення","folder":[
            {"title":"2 серія","file":"https://cdn.example.org/episode2.m3u8"}
        ]}];</script>"#;
        let page = Bamboo::episode_page(&request, body).expect("episode index");
        let server = &page.work.parts[0].segments[0].tracks[0];
        assert_eq!(server.key, "bambooua");
        assert_eq!(
            server.deferred_key.as_deref(),
            Some("links.v1.builtin.bambooua.series.h.ep-2.dorama.21-sky")
        );
        assert!(server.url.is_none());
    }
}
