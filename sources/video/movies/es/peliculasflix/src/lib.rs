// SPDX-License-Identifier: GPL-3.0-or-later
//! Catalog GETs are separate from the explicitly selected ESPlay lookup.
//! No arbitrary embedded URL, label or catalog HTTP state enters a handle.
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};
use europe_video::{Fail, Result, decode, get, https, identifier, text};
use omnira_cloud_video::renditions;
use omnira_regional_video::{
    Guest, Site, media,
    web::{self, field, rows},
};
use omnira_source_sdk::{
    content::{MetadataValue, Page, Request, Track},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
    templates::{media::Edition, playback::load_links},
};
use serde_json::Value;
use std::collections::BTreeMap;

mod buttons;

const PLAYER: &str = "https://pelisplus.esplay.io";
struct SiteEs;
type PeliculasFlix = Guest<SiteEs, 5>;
omnira_source_sdk::export_extended_source!(PeliculasFlix);

fn film(path: &str) -> Option<&str> {
    let slug = web::route(path)
        .ok()?
        .trim_end_matches('/')
        .strip_prefix("pelicula/")?;
    (identifier(slug) && !slug.contains('.')).then_some(path)
}

fn local(href: &str) -> Option<&str> {
    let local = href.strip_prefix(SiteEs::BASE).unwrap_or(href);
    film(local.strip_prefix('/').unwrap_or(local))
}

fn cover(row: &web::Row) -> Option<String> {
    (2..row.len()).find_map(|index| {
        let value = field(row, index)?;
        let url = web::direct_url(SiteEs::BASE, value)?;
        let local = url.strip_prefix(SiteEs::BASE)?.strip_prefix('/')?;
        if local.starts_with('/') || local.contains(['?', ':', '%']) || value.contains("..") {
            return None;
        }
        https(&url)?;
        Some(url)
    })
}

fn entries(url: &str, selector: &str) -> Result<BookPage> {
    let mut page = web::empty();
    for row in rows(
        &get(url)?,
        selector,
        &[
            ("a[href*='/pelicula/'], a[href^='pelicula/']", "href"),
            (".item-detail p", ""),
            ("img.poster", "data-src"),
            ("img.poster", "src"),
            ("img", "data-src"),
            ("img", "src"),
        ],
        256,
    )? {
        let Some(path) = field(&row, 0).and_then(local) else {
            continue;
        };
        let Some(name) = field(&row, 1).and_then(|s| text(s, 512)) else {
            continue;
        };
        let key = format!("{}/{path}", SiteEs::BASE);
        if !page.books.iter().any(|item| item.key == key) {
            page.books.push(BookItem {
                key,
                title: name.into(),
                author: None,
                cover_url: cover(&row),
            });
        }
    }
    Ok(page)
}

fn video_id(id: &str) -> bool {
    identifier(id) && !id.contains('.') && id.len() <= 80
}

// data-server is an ordinary Base64 HTML attribute of a public button.
// It never supplies a network target directly.
fn button(attr: &str) -> Option<String> {
    if attr.len() > 384 {
        return None;
    }
    let bytes = STANDARD
        .decode(attr)
        .or_else(|_| STANDARD_NO_PAD.decode(attr))
        .ok()?;
    let value = String::from_utf8(bytes).ok()?;
    (!value.contains(char::is_whitespace) && !value.contains(char::is_control)).then_some(value)
}

fn player_id(attr: &str) -> Option<String> {
    let value = button(attr)?;
    let id = value.strip_prefix(PLAYER)?.strip_prefix("/player.html#")?;
    video_id(id).then(|| id.to_owned())
}

fn variant(text: &str) -> Option<(&'static str, &'static str)> {
    let label = text.to_lowercase();
    let mut matched = [
        ("latino", "Latino"),
        ("castellano", "Castellano"),
        ("subtitulado", "Subtitulado"),
        ("ingles", "Inglés"),
    ]
    .into_iter()
    .filter(|(k, _)| label.contains(*k) || (*k == "ingles" && label.contains("inglés")));
    let item = matched.next()?;
    matched.next().is_none().then_some(item)
}

// Missing numbers are the legacy unnumbered option. An explicit but
// malformed or repeated marker must never collapse onto that option.
fn number(label: &str) -> Option<u32> {
    let lower = label.to_lowercase().replace("opci\u{f3}n", "opcion");
    let Some((_, rest)) = lower.split_once("opcion") else {
        return Some(0);
    };
    if rest.contains("opcion") {
        return None;
    }
    let token = rest
        .trim_start()
        .strip_prefix(':')
        .unwrap_or(rest)
        .trim_start();
    let digits = token.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=2).contains(&digits) || token[digits..].starts_with(|c: char| c.is_alphanumeric()) {
        return None;
    }
    let n = token[..digits].parse().ok()?;
    (1..=99).contains(&n).then_some(n)
}

fn player_key(name: &str, n: u32) -> String {
    format!("esplay-{name}-{n}")
}

fn provider(key: &str) -> Option<&'static str> {
    let (name, n) = key.strip_prefix("esplay-")?.split_once('-')?;
    let (language, display) = variant(name)?;
    let i = n.parse::<u32>().ok()?;
    (i <= 99 && player_key(language, i) == key).then_some(display)
}

fn servers(buttons: &[web::Row]) -> PageChoices {
    let mut selected = PageChoices::new();
    let mut ambiguous = std::collections::BTreeSet::new();
    for row in buttons {
        let Some(id) = field(row, 0).and_then(player_id) else {
            continue;
        };
        let Some((name, display, n)) = buttons::option(row) else {
            continue;
        };
        let key = player_key(name, n);
        if selected.get(&key).is_some_and(|(prior, _)| prior != &id) {
            ambiguous.insert(key);
            continue;
        }
        let title = if n == 0 {
            display.into()
        } else {
            format!("{display} {n}")
        };
        selected.insert(key, (id, title));
    }
    selected.retain(|key, _| !ambiguous.contains(key));
    selected
}

type PageChoices = BTreeMap<String, (String, String)>;

impl Site for SiteEs {
    const ID: &'static str = "org.omnira.es.peliculasflix";
    const NAME: &'static str = "PeliculasFlix";
    const LANG: &'static str = "es";
    const BASE: &'static str = "https://pelisflixhd.love";
    const INFO: &'static str =
        "Películas por idioma y opción. El servidor de vídeo requiere autorización por separado.";
    const HTML: bool = true;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[("home", "Películas")];

    fn list(_: &str, page: u32) -> Result<BookPage> {
        if page > 1 {
            return Ok(web::empty());
        }
        entries(&format!("{}/", Self::BASE), "section dl div.movie-item")
    }
    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page > 1 {
            return Ok(web::empty());
        }
        if query.contains(['/', '\\', '%']) || matches!(query, "." | "..") {
            return Err(Fail::Permission);
        }
        entries(
            &format!("{}/busqueda/{}", Self::BASE, encode_query_component(query)),
            "div.movie-item",
        )
    }
    fn kind(path: &str) -> Result<&'static str> {
        film(path).map(|_| "movie").ok_or(Fail::Permission)
    }
    fn details(path: &str) -> Result<BookDetails> {
        Self::kind(path)?;
        let url = format!("{}/{path}", Self::BASE);
        let result = rows(
            &get(&url)?,
            "html",
            &[
                ("h1.title span[itemprop=name]", ""),
                ("div.description p", ""),
                ("img[alt*=poster]", "data-src"),
                ("img[alt*=poster]", "src"),
            ],
            1,
        )?;
        let row = result.first().ok_or(Fail::InvalidResponse)?;
        let title = field(row, 0)
            .and_then(|s| text(s, 512))
            .ok_or(Fail::InvalidResponse)?;
        Ok(BookDetails {
            key: url,
            title: title.into(),
            author: None,
            status: None,
            cover_url: cover(row),
            description: field(row, 1).and_then(|s| text(s, 8192)).map(str::to_owned),
            genres: vec![],
        })
    }
    fn episodes(request: &Request) -> Result<Page> {
        if request.cursor.is_some() {
            return Err(Fail::Stale);
        }
        Self::kind(&request.work_key)?;
        let html = get(&format!("{}/{}", Self::BASE, request.work_key))?;
        let edition = Edition::movie();
        let mut work = edition.work(&request.work_key, Self::NAME, vec![]);
        let mut tracks = Vec::new();
        let buttons = buttons::read(&html)?;
        for (key, (id, name)) in servers(&buttons) {
            let mut track = Track::playback_server(
                &key,
                "video",
                &format!("ESPlay {name}"),
                &format!("builtin.{key}.movie.{id}"),
            )?;
            track.seekable = true;
            track.language = buttons::language(&key);
            track.edition = Some(name);
            tracks.push(track);
            work.metadata.insert(
                format!("omnira.playback.provider.{key}"),
                MetadataValue {
                    version: 1,
                    values: BTreeMap::from([("origin".into(), PLAYER.into())]),
                },
            );
        }
        if omnira_regional_video::routing::ROUTING.supported() {
            buttons::append(&request.work_key, &buttons, &mut tracks, &mut work.metadata)?;
        }
        if tracks.is_empty() {
            return Err(Fail::Unavailable);
        }
        if tracks.len() > 16 {
            return Err(Fail::InvalidResponse);
        }
        work.parts
            .push(edition.part("movie", Self::NAME, vec![edition.segment("main", tracks)]));
        Ok(work.into())
    }
    fn links(request: &Request, handle: &str, key: &str) -> Result<Page> {
        if key.starts_with("frame-") {
            return buttons::selected(request, handle, key);
        }
        let voice = provider(key).ok_or(Fail::Permission)?;
        let id = handle
            .strip_prefix(&format!("builtin.{key}.movie."))
            .filter(|id| video_id(id))
            .ok_or(Fail::Permission)?;
        load_links(request, Edition::movie(), Self::NAME, |_, _, links| {
            let raw = get(&format!("{PLAYER}/video/{id}"))?;
            let json: Value = decode(&raw)?;
            if !renditions::direct(&json)
                || [
                    "premium",
                    "isPremium",
                    "blocked",
                    "requiresLogin",
                    "requiresAuth",
                    "encrypted",
                    "protected",
                    "isDrm",
                    "cookie",
                    "authorization",
                    "requestHeaders",
                    "referrer",
                ]
                .iter()
                .any(|name| {
                    !matches!(
                        json.get(*name),
                        None | Some(Value::Bool(false) | Value::Null)
                    )
                })
            {
                return Err(Fail::Permission);
            }
            if json
                .get("id")
                .is_some_and(|value| value.as_str() != Some(id))
            {
                return Err(Fail::Stale);
            }
            let file = json["file"].as_str().ok_or(Fail::Unavailable)?;
            let relative;
            let url = if file.starts_with('/') && !file.starts_with("//") {
                relative = format!("{PLAYER}{file}");
                https(&relative)
            } else {
                https(file)
            }
            .ok_or(Fail::Unavailable)?;
            let mut track = media::video(
                url,
                None,
                "ESPlay",
                ["label", "quality"]
                    .into_iter()
                    .find_map(|field| json[field].as_str().and_then(media::quality)),
                None,
                None,
                key,
            )
            .ok_or(Fail::Unavailable)?;
            track.edition = Some(voice.into());
            track.language = buttons::language(key);
            links.add(track)?;
            Ok(None)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_button_is_not_a_request_target() {
        assert_eq!(
            player_id(&STANDARD.encode(format!("{PLAYER}/player.html#item7"))).as_deref(),
            Some("item7")
        );
        for bad in [
            "https://example.org/player.html#item7",
            "https://pelisplus.esplay.io.example.org/player.html#item7",
            "https://pelisplus.esplay.io/player.html#item7?extra=1",
            "https://pelisplus.esplay.io/player.html#../next",
        ] {
            assert!(player_id(&STANDARD.encode(bad)).is_none());
        }
    }

    #[test]
    fn no_ambiguous_edition_or_option() {
        assert_eq!(provider("esplay-castellano-3"), Some("Castellano"));
        assert!(provider("esplay-latino-03").is_none());
        assert_eq!(number("Latino Opcion: 3"), Some(3));
        assert_eq!(number("Latino Opcion: 2 Opcion 3"), None);
        assert_eq!(number("Latino Opcion: 2a"), None);
        assert_eq!(number("Latino Opcion: 720p"), None);
        assert_eq!(number("Latino 720p"), Some(0));
        assert!(variant("Latino / Castellano").is_none());
        assert_eq!(number("Inglés · Opción 8"), Some(8));
    }
}
