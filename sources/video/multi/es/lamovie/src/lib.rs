// SPDX-License-Identifier: GPL-3.0-or-later
//! Anonymous catalog requests. The chosen server never runs in this guest.
mod episodes;

use europe_video::{Fail, Result, decode, get, identifier, text};
use film_controls::{coordinate::excluded, frames::Frames};
use omnira_cloud_video::{factory, identity::Kind, renditions};
use omnira_regional_video::{Guest, Site, web};
use omnira_source_sdk::{
    content::{Page, Request},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
};
use serde_json::Value;
use std::collections::BTreeSet;

struct LaMovie;
omnira_source_sdk::export_extended_source!(Guest<LaMovie, 3>);

const API: &str = "https://lamovie.org/wp-api/v1";
const TYPES: &[(&str, &str, Kind)] = &[
    ("movies", "peliculas", Kind::Movie),
    ("tvshows", "series", Kind::Series),
    ("animes", "animes", Kind::Anime),
    ("novels", "novelas", Kind::Series),
];

fn number(raw: &str) -> Option<u32> {
    let n = raw.parse::<u32>().ok()?;
    (n > 0 && n.to_string() == raw).then_some(n)
}

fn id(value: &Value) -> Option<u32> {
    u32::try_from(value.as_u64()?).ok().filter(|n| *n > 0)
}

fn work(path: &str) -> Result<(&'static str, Kind, &str)> {
    let (section, slug) = web::route(path)?.split_once('/').ok_or(Fail::Permission)?;
    let (kind, _, format) = TYPES
        .iter()
        .find(|entry| entry.1 == section)
        .ok_or(Fail::Permission)?;
    if !identifier(slug) || slug.contains('.') || slug.len() > 140 || excluded(slug) {
        return Err(Fail::Permission);
    }
    Ok((kind, *format, slug))
}

fn public(row: &Value) -> bool {
    row.is_object()
        && renditions::direct(row)
        && [
            "premium",
            "locked",
            "private",
            "restricted",
            "adult",
            "nsfw",
            "paid",
            "blocked",
            "requiresLogin",
            "requiresAuth",
            "isDrm",
            "encrypted",
            "protected",
            "subscriptionRequired",
            "password",
        ]
        .iter()
        .all(|key| matches!(row.get(*key), None | Some(Value::Null | Value::Bool(false))))
}

// LaMoviePost.trailer is a supplementary URL on a full catalog record.
// Ignore that URL without ever lifting the preview filter on player data.
fn discard_promo(post: &mut Value) {
    if post["trailer"]
        .as_str()
        .is_some_and(|url| url.is_empty() || europe_video::https(url).is_some())
        && let Some(fields) = post.as_object_mut()
    {
        fields.remove("trailer");
    }
}

fn request(route: &str) -> Result<Value> {
    let mut response: Value = decode(&get(&format!("{API}/{route}"))?)?;
    if response["error"].as_bool() != Some(false) {
        return Err(Fail::Unavailable);
    }
    if route.starts_with("single/") && route.contains("?slug=") {
        discard_promo(&mut response["data"]);
    }
    if !public(&response) || !public(&response["data"]) {
        return Err(Fail::Permission);
    }
    Ok(response["data"].take())
}

fn title(row: &Value) -> Option<&str> {
    let name = text(row["title"].as_str()?, 256)?;
    (!excluded(name) && !name.contains(['<', '>'])).then_some(name)
}

fn poster(row: &Value) -> Option<String> {
    let file = row["images"]["poster"].as_str()?.strip_prefix('/')?;
    if file.len() > 220
        || !file.split('/').all(identifier)
        || !file
            .rsplit_once('.')
            .is_some_and(|(_, ext)| matches!(ext, "jpg" | "jpeg" | "webp" | "png"))
    {
        return None;
    }
    Some(format!("{}/wp-content/uploads/{file}", LaMovie::BASE))
}

fn catalog(mut data: Value, expected: Option<(&str, u32)>) -> Result<BookPage> {
    let list = data["posts"]
        .as_array_mut()
        .filter(|p| p.len() <= 26)
        .ok_or(Fail::InvalidResponse)?;
    let mut result = web::empty();
    let mut known = BTreeSet::new();
    for post in list {
        discard_promo(post);
        let Some(what) = post["type"].as_str() else {
            continue;
        };
        let Some((_, section, _)) = TYPES.iter().find(|item| item.0 == what) else {
            continue;
        };
        if !public(post) || expected.is_some_and(|(kind, _)| kind != what) {
            continue;
        }
        let Some(name) = title(post) else { continue };
        let Some(slug) = post["slug"].as_str() else {
            continue;
        };
        let path = format!("{section}/{slug}");
        if work(&path).is_err() || !known.insert(path.clone()) {
            continue;
        }
        result.books.push(BookItem {
            key: format!("{}/{path}", LaMovie::BASE),
            title: name.to_owned(),
            author: None,
            cover_url: poster(post),
        });
    }
    if let Some((_, page)) = expected
        && let Some(p) = data.get("pagination")
        && !p.is_null()
    {
        if id(&p["current_page"]) != Some(page) {
            return Err(Fail::Stale);
        }
        result.has_next_page = id(&p["last_page"]).is_some_and(|last| last > page) && page < 1000;
    }
    Ok(result)
}

fn detail(path: &str) -> Result<(u32, Value)> {
    let (kind, _, slug) = work(path)?;
    let post = request(&format!("single/{kind}?slug={slug}&postType={kind}"))?;
    if post["slug"] != slug || post["type"] != kind {
        return Err(Fail::Stale);
    }
    if title(&post).is_none() {
        return Err(Fail::Unavailable);
    }
    Ok((id(&post["_id"]).ok_or(Fail::InvalidResponse)?, post))
}

impl Site for LaMovie {
    const ID: &'static str = "org.omnira.es.lamovie";
    const NAME: &'static str = "LaMovie";
    const LANG: &'static str = "es";
    const BASE: &'static str = "https://lamovie.org";
    const INFO: &'static str = "Películas, series y anime. Elige un episodio y revisa los permisos de cada reproductor por separado.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Películas recientes"),
        ("popular", "Películas populares"),
        ("series", "Series recientes"),
        ("series-popular", "Series populares"),
        ("anime", "Anime"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let (kind, order) = match section {
            "latest" => ("movies", "latest"),
            "popular" => ("movies", "popular"),
            "series" => ("tvshows", "latest"),
            "series-popular" => ("tvshows", "popular"),
            "anime" => ("animes", "latest"),
            _ => return Err(Fail::Unsupported),
        };
        catalog(
            request(&format!(
                "listing/{kind}?page={page}&orderBy={order}&order=desc&postType={kind}&postsPerPage=20"
            ))?,
            Some((kind, page)),
        )
    }
    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 || excluded(query) {
            return Ok(web::empty());
        }
        let q = encode_query_component(query).replace("%20", "+");
        catalog(
            request(&format!("search?q={q}&postType=any&postsPerPage=26"))?,
            None,
        )
    }
    fn kind(path: &str) -> Result<&'static str> {
        Ok(work(path)?.1.as_str())
    }
    fn details(path: &str) -> Result<BookDetails> {
        let (_, post) = detail(path)?;
        Ok(BookDetails {
            key: format!("{}/{path}", Self::BASE),
            title: title(&post).ok_or(Fail::InvalidResponse)?.into(),
            description: post["overview"]
                .as_str()
                .and_then(|v| text(v, 8192))
                .map(str::to_owned),
            author: None,
            cover_url: poster(&post),
            status: None,
            genres: vec![],
        })
    }
    fn episodes(req: &Request) -> Result<Page> {
        episodes::index(req)
    }
    fn links(req: &Request, _: &str, provider: &str) -> Result<Page> {
        if provider != "lamovie" || !omnira_regional_video::routing::ROUTING.supported() {
            return Err(Fail::Permission);
        }
        let choice = factory::selected(req)?;
        let selected = episodes::revalidate(choice.kind, choice.payload)?;
        let data = request(&format!("player?postId={selected}&demo=0"))?;
        if data.get("postId").is_some_and(|v| id(v) != Some(selected)) {
            return Err(Fail::Stale);
        }
        let mut choices = Frames::default();
        let embeds = data["embeds"]
            .as_array()
            .filter(|v| v.len() <= 64)
            .ok_or(Fail::InvalidResponse)?;
        for row in embeds {
            if !public(row) || row.get("postId").is_some_and(|v| id(v) != Some(selected)) {
                continue;
            }
            let Some(url) = row["url"].as_str() else {
                continue;
            };
            let hint = ["lang", "quality", "server"]
                .iter()
                .filter_map(|key| row[*key].as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if hint.len() <= 160 && !hint.chars().any(char::is_control) {
                choices.push(url, &hint, choice.kind.as_str());
            }
        }
        choices.selected(req, choice.kind.edition(), Self::NAME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_series_and_a_movie_are_distinct_even_with_the_same_slug() {
        assert_eq!(LaMovie::kind("peliculas/mar"), Ok("movie"));
        assert_eq!(LaMovie::kind("series/mar"), Ok("series"));
        assert_eq!(LaMovie::kind("novelas/mar"), Ok("series"));
        for route in [
            "series/a/b",
            "animes/a?token",
            "movies/b",
            "/series/a",
            "series/../a",
            "animes/premium",
        ] {
            assert!(work(route).is_err());
        }
    }
}
