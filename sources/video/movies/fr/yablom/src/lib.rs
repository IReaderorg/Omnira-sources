// SPDX-License-Identifier: Apache-2.0
//! Yakmov (upstream Yablom). Restrict lookup to the public catalog route
//! and a single explicitly linked player on the same site.
use omnira_regional_video::{
    Guest, media,
    web::{self, Episode, Hosted, Result, Web, field},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
    templates::playback::Links,
};
use serde_json::Value;
use std::collections::BTreeSet;

const FOLDER: &str = "65b2ee4";

struct Registration;

fn ordinary(text: &str) -> bool {
    !text.contains("18+")
        && !text.contains("+18")
        && !text
            .to_ascii_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|s| {
                matches!(
                    s,
                    "adult"
                        | "adulte"
                        | "adultes"
                        | "nsfw"
                        | "xxx"
                        | "érotique"
                        | "premium"
                        | "trailer"
                        | "annonce"
                        | "extrait"
                        | "preview"
                )
            })
}

fn listing(query: &str, page: u32) -> Result<BookPage> {
    let offset = page
        .checked_sub(1)
        .and_then(|p| p.checked_mul(20))
        .ok_or(Failure::InvalidResponse)?;
    let url = format!("{query}&offset={offset}&limit=20&folder={FOLDER}&pr=zagziv");
    let data = web::fetch::<Registration>(&url)?;
    let root: Value = serde_json::from_str(&data).map_err(|_| Failure::InvalidResponse)?;
    if root
        .get("offset")
        .is_some_and(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()) != Some(offset.into()))
    {
        return Err(Failure::Stale);
    }
    let entries = root["films"].as_array().ok_or(Failure::InvalidResponse)?;
    let mut result = web::empty();
    let mut seen = BTreeSet::new();
    for item in entries.iter().take(20) {
        let (Some(link), Some(title)) = (item["link"].as_str(), item["title"].as_str()) else {
            continue;
        };
        if !ordinary(title)
            || ["adult", "premium", "drm", "locked"]
                .iter()
                .any(|k| !item[*k].is_null() && item[*k].as_bool() != Some(false))
        {
            continue;
        }
        if let Some(book) = web::item::<Registration>(link, title, item["poster"].as_str())
            && seen.insert(book.key.clone())
        {
            result.books.push(book);
        }
    }
    result.has_next_page = !result.books.is_empty() && root["hasMore"].as_bool() == Some(true);
    Ok(result)
}

fn verify(body: &str, path: &str) -> Result<()> {
    for row in web::rows(body, "link[rel=canonical]", &[("", "href")], 4)? {
        if field(&row, 0).and_then(web::path::<Registration>) != Some(path) {
            return Err(Failure::Stale);
        }
    }
    Ok(())
}

fn frame(body: &str) -> Result<String> {
    let blocked = ":is([hidden],[data-premium],[data-protected],[data-locked],[data-drm],[data-license],[data-cookie],[data-headers],[data-key],[data-encrypted],.locked,.premium)";
    if !web::rows(
        body,
        &format!("{blocked} iframe.lecteur__film,iframe.lecteur__film{blocked}"),
        &[("", "src")],
        2,
    )?
    .is_empty()
    {
        return Err(Failure::Unavailable);
    }
    let selector = concat!(
        "iframe.lecteur__film[src]:not([hidden]):not([data-drm]):not([data-license])",
        ":not([data-key]):not([data-encrypted]):not([data-headers]):not([data-cookie])"
    );
    let frames = web::rows(body, selector, &[("", "src")], 2)?;
    let [row] = frames.as_slice() else {
        return Err(Failure::Unavailable);
    };
    let value = field(row, 0).ok_or(Failure::Unavailable)?;
    if !value.starts_with('/') && !value.starts_with(Registration::BASE) {
        return Err(Failure::Permission);
    }
    let path = web::path::<Registration>(value).ok_or(Failure::Permission)?;
    if !ordinary(path) {
        return Err(Failure::Permission);
    }
    Ok(format!("{}/{path}", Registration::BASE))
}

// A single literal HLS file, with no script evaluation, exchange,
// encrypted payload or custom player headers. Ambiguous scripts fail.
fn playlist(html: &str) -> Result<&str> {
    let mut found = None;
    for fragment in html.split("<script").skip(1).take(64) {
        let Some((attrs, raw)) = fragment.split_once('>') else {
            continue;
        };
        let Some((code, _)) = raw.split_once("</script>") else {
            continue;
        };
        if attrs.to_ascii_lowercase().contains("src")
            || code.len() > 65536
            || !code.contains("file")
        {
            continue;
        }
        let lower = code.to_ascii_lowercase();
        if [
            "drm",
            "widevine",
            "fairplay",
            "license",
            "authorization",
            "encrypted",
            "headers",
            "cookie",
            "referer",
            "trailer",
            "preview",
            "advertising",
        ]
        .iter()
        .any(|v| lower.contains(v))
        {
            continue;
        }
        for (i, _) in code.match_indices("file") {
            let (mut before, mut after) = (&code[..i], &code[i + 4..]);
            if let Some(q) = before
                .chars()
                .next_back()
                .filter(|ch| matches!(ch, '\'' | '"'))
            {
                before = &before[..before.len() - 1];
                let Some(tail) = after.strip_prefix(q) else {
                    continue;
                };
                after = tail;
            }
            if !before.trim_end().ends_with(['{', ',']) {
                continue;
            }
            let Some(rest) = after.trim_start().strip_prefix(':').map(str::trim_start) else {
                continue;
            };
            let Some(quote) = rest.chars().next().filter(|&c| matches!(c, '"' | '\'')) else {
                continue;
            };
            let Some((url, suffix)) = rest[1..].split_once(quote) else {
                continue;
            };
            if !suffix.trim_start().starts_with([',', '}'])
                || !url.ends_with(".m3u8")
                || url.contains(['?', '#', '%', '\\'])
                || !ordinary(url)
                || !url.starts_with("https://")
            {
                continue;
            }
            if found.replace(url).is_some_and(|old| old != url) {
                return Err(Failure::InvalidResponse);
            }
        }
    }
    found.ok_or(Failure::Unavailable)
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.fr.yablom";
    const KEY: &'static str = "yablom";
    const NAME: &'static str = "Yakmov";
    const LANG: &'static str = "fr";
    const BASE: &'static str = "https://zagziv.com";
    const INFO: &'static str = "Films et documentaires. Seules les listes HLS publiques du lecteur du site sont proposées.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("popular", "À l’affiche"),
        ("animation", "Animation"),
        ("documentary", "Documentaire"),
        ("show", "Spectacle"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let id = match section {
            "popular" => 29,
            "animation" => 2,
            "documentary" => 26,
            "show" => 3,
            _ => return Err(Failure::Unsupported),
        };
        listing(
            &format!("{}/{FOLDER}/api_category.php?catid={id}", Self::BASE),
            page,
        )
    }

    fn search(text: &str, page: u32) -> Result<BookPage> {
        if !ordinary(text) {
            return Ok(web::empty());
        }
        let base = format!("{}/{FOLDER}/api_search.php", Self::BASE);
        listing(&web::query(&base, "searchword", text)?, page)
    }

    fn kind(path: &str) -> Result<&'static str> {
        if !web::route(path)?.starts_with(&format!("{FOLDER}/"))
            || !ordinary(path)
            || path
                .split('/')
                .nth(1)
                .is_none_or(|v| matches!(v, "" | "home" | "c"))
        {
            return Err(Failure::Permission);
        }
        Ok("movie")
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        verify(body, path)?;
        let info = web::info::<Self>(
            path,
            body,
            &[
                ("h1.titre-lettres", ""),
                ("p.resume__texte", ""),
                ("a.grande-affiche img", "src"),
            ],
            Some("a.genre"),
        )?;
        if !ordinary(&info.title) || info.genres.iter().any(|tag| !ordinary(tag)) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, body)?;
        frame(body)?;
        web::film::<Self>(path, &info.title)
    }

    fn playable(target: &str) -> bool {
        Self::kind(target).is_ok()
    }

    fn resolve(page: &str, body: &str, links: &mut Links) -> Result<()> {
        let path = web::path::<Self>(page).ok_or(Failure::Permission)?;
        Self::details(path, body)?;
        let player = frame(body)?;
        if player == page {
            return Err(Failure::InvalidResponse);
        }
        let player_body = web::fetch::<Self>(&player)?;
        verify(
            &player_body,
            web::path::<Self>(&player).ok_or(Failure::Permission)?,
        )?;
        let url = playlist(&player_body)?;
        let video = media::video(url, Some("hls"), Self::NAME, None, None, None, "master")
            .ok_or(Failure::Unavailable)?;
        links.add(video)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn literal_sources_only() {
        for code in [
            r#"{"file" : "https://cdn.example.org/a.m3u8"}"#,
            "{'file': 'https://cdn.example.org/a.m3u8'}",
        ] {
            assert_eq!(
                playlist(&format!("<script>var x={code}</script>")).ok(),
                Some("https://cdn.example.org/a.m3u8")
            );
        }
        for code in [
            "{profile:'https://cdn.example.org/a.m3u8'}",
            "{file: func()}",
            "{file:'https://cdn.example.org/a.m3u8' + extra}",
        ] {
            assert!(playlist(&format!("<script>var x={code}</script>")).is_err());
        }
    }
}
omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);
