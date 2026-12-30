// SPDX-License-Identifier: GPL-3.0-or-later
//! Spanish Hackstore REST registration, independent of PlavioHD.
mod selection;
use europe_video::{Fail, Result, decode, get, https, text};
use film_controls::coordinate::excluded;
use omnira_cloud_video::renditions;
use omnira_regional_video::{Guest, Site};
use omnira_source_sdk::{
    content::{Page, Request},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
};
use serde_json::Value;
use std::collections::BTreeSet;

struct Hackstore;
type Package = Guest<Hackstore>;
omnira_source_sdk::export_extended_source!(Package);

fn public(v: &Value) -> bool {
    v.as_object().is_some_and(|fields| {
        renditions::direct(v)
            && fields.iter().all(|(k, v)| {
                v.is_null()
                    || v.as_bool() == Some(false)
                    || !matches!(
                        k.to_ascii_lowercase().as_str(),
                        "locked"
                            | "private"
                            | "paid"
                            | "premium"
                            | "restricted"
                            | "protected"
                            | "requireslogin"
                            | "adult"
                            | "nsfw"
                            | "auth"
                            | "token"
                            | "signature"
                            | "password"
                            | "expires"
                            | "expiresat"
                            | "error"
                    )
            })
    })
}

fn data(route: &str) -> Result<Value> {
    let mut result: Value = decode(&get(&format!("{}/api/rest/{route}", Hackstore::BASE))?)?;
    if !public(&result) {
        return Err(Fail::Permission);
    }
    if result["data"].is_null() {
        return Err(Fail::InvalidResponse);
    }
    Ok(result["data"].take())
}

fn array(raw: &Value, limit: usize) -> Result<&[Value]> {
    raw.as_array()
        .filter(|list| list.len() <= limit)
        .map(Vec::as_slice)
        .ok_or(Fail::InvalidResponse)
}

fn numeric(v: &Value) -> Result<u32> {
    v.as_u64()
        .and_then(|id| u32::try_from(id).ok())
        .filter(|n| *n > 0)
        .ok_or(Fail::InvalidResponse)
}

#[derive(Clone, Copy)]
struct Work<'a> {
    section: &'a str,
    slug: &'a str,
}

impl<'a> Work<'a> {
    fn new(section: &'a str, slug: &'a str) -> Result<Self> {
        if !matches!(section, "movies" | "tvshows" | "animes")
            || !(1..=120).contains(&slug.len())
            || excluded(slug)
            || !slug
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(Fail::Permission);
        }
        Ok(Self { section, slug })
    }
    fn parse(key: &'a str) -> Result<Self> {
        let (section, slug) = key.split_once('/').ok_or(Fail::Permission)?;
        Self::new(section, slug)
    }
    fn kind(self) -> &'static str {
        match self.section {
            "movies" => "movie",
            "tvshows" => "series",
            _ => "anime",
        }
    }
    fn read(self) -> Result<Value> {
        let v = data(&format!(
            "single?post_name={}&post_type={}",
            self.slug, self.section
        ))?;
        if !public(&v) {
            return Err(Fail::Permission);
        }
        if v["type"] != self.section || v["slug"] != self.slug {
            return Err(Fail::Stale);
        }
        title(&v).ok_or(Fail::InvalidResponse)?;
        numeric(&v["_id"])?;
        Ok(v)
    }
}

fn title(item: &Value) -> Option<&str> {
    text(item["title"].as_str()?, 256).filter(|s| !excluded(s))
}
fn cover(item: &Value) -> Option<String> {
    let image = item["images"]["poster"].as_str()?;
    if !image.starts_with('/') || image.contains(['?', '#', '%']) || image.contains("..") {
        return None;
    }
    let url = format!("{}/wp-content/uploads{image}", Hackstore::BASE);
    https(&url)?;
    Some(url)
}

fn cards(section: &str, items: &Value, books: &mut Vec<BookItem>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for row in array(items, 128)? {
        if !public(row) || row["type"] != section {
            continue;
        }
        let (Some(title), Some(slug)) = (title(row), row["slug"].as_str()) else {
            continue;
        };
        if Work::new(section, slug).is_err() || !seen.insert(slug) {
            continue;
        }
        books.push(BookItem {
            key: format!("{}/{section}/{slug}", Hackstore::BASE),
            title: title.into(),
            author: None,
            cover_url: cover(row),
        });
    }
    Ok(())
}

fn genre(id: &Value) -> Option<String> {
    Some(
        match id.as_u64()? {
            24 => "Crimen",
            25 => "Comedia",
            26 => "Romance",
            50 => "Familia",
            51 => "Fantasía",
            71 => "Animación",
            72 => "Aventura",
            96 => "Acción",
            114 => "Drama",
            115 => "Misterio",
            116 => "Suspense",
            270 => "Terror",
            293 => "Ciencia ficción",
            375 => "Historia",
            1094 => "Bélica",
            1184 => "Western",
            1968 => "Música",
            2292 => "Película de TV",
            3118 => "Documental",
            4178 => "Sci-Fi & Fantasy",
            4179 => "Action & Adventure",
            5008 => "Kids",
            7925 => "War & Politics",
            11652 => "Reality",
            18775 => "Soap",
            45999 => "Talk",
            _ => return None,
        }
        .into(),
    )
}

impl Site for Hackstore {
    const ID: &'static str = "org.omnira.es.hackstore";
    const NAME: &'static str = "Hackstore";
    const BASE: &'static str = "https://hackstore2.com";
    const LANG: &'static str = "es";
    const INFO: &'static str =
        "Películas, series y anime con enlaces públicos a reproductores compatibles.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("premieres", "Películas de estreno"),
        ("movies", "Películas"),
        ("tvshows", "Series"),
        ("animes", "Animes"),
    ];
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const PLAYBACK_STEPS: bool = true;

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let mut books = vec![];
        if section == "premieres" {
            if page == 1 {
                cards(
                    "movies",
                    &data("sliders?type=movies&listing=0")?,
                    &mut books,
                )?;
            }
        } else {
            let items = data(&format!("listing?post_type={section}&page={page}"))?;
            if !public(&items) {
                return Err(Fail::Permission);
            }
            cards(section, &items["posts"], &mut books)?;
        }
        Ok(BookPage {
            has_next_page: section != "premieres" && !books.is_empty(),
            books,
        })
    }
    fn search(term: &str, page: u32) -> Result<BookPage> {
        let query = encode_query_component(term);
        let mut books = vec![];
        for section in ["movies", "tvshows", "animes"] {
            let response = data(&format!(
                "search?post_type={section}&query={query}&page={page}"
            ))?;
            if !public(&response) {
                return Err(Fail::Permission);
            }
            cards(section, &response["posts"], &mut books)?;
        }
        Ok(BookPage {
            has_next_page: !books.is_empty(),
            books,
        })
    }
    fn kind(path: &str) -> Result<&'static str> {
        Ok(Work::parse(path)?.kind())
    }
    fn details(path: &str) -> Result<BookDetails> {
        let item = Work::parse(path)?.read()?;
        Ok(BookDetails {
            key: format!("{}/{path}", Self::BASE),
            title: title(&item).ok_or(Fail::InvalidResponse)?.into(),
            author: None,
            description: item["overview"]
                .as_str()
                .and_then(|s| text(s, 8192))
                .map(str::to_owned),
            genres: item["genres"]
                .as_array()
                .into_iter()
                .flatten()
                .take(64)
                .filter_map(genre)
                .collect(),
            cover_url: cover(&item),
            status: None,
        })
    }
    fn episodes(req: &Request) -> Result<Page> {
        selection::index(req)
    }
    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page> {
        if provider != "hackstore" {
            return Err(Fail::Permission);
        }
        selection::open(req, handle)
    }
}
