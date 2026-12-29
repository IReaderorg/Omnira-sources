// SPDX-License-Identifier: GPL-3.0-or-later
//! The public Cinemeta branch of Catalogue.fetchFromCinemeta and ImdbService.
use super::{BookDetails, BookPage, CATALOG, Failure, Result, SUGGEST, Value, fetch, json, text};
use omnira_source_sdk::{protocol::BookItem, simple::encode_query_component};
use std::collections::BTreeSet;

pub(super) const SECTIONS: &[(&str,&str)] = &[
    ("movie-trending","Trending movies"), ("series-trending","Trending series"),
    ("movie-popular","Popular movies"), ("series-popular","Popular series"),
    ("movie-drama","Drama movies"), ("series-drama","Drama series"),
    ("movie-action","Action movies"), ("series-action","Action series"),
    ("movie-comedy","Comedy movies"), ("series-comedy","Comedy series"),
    ("movie-thriller-crime","Thriller / crime movies"),
    ("series-thriller-crime","Thriller / crime series"),
    ("movie-sci-fi-fantasy","Science fiction movies"),
    ("series-sci-fi-fantasy","Science fiction series"),
];

#[derive(Clone, Copy)]
pub(super) struct Work<'a> {
    pub kind: &'static str,
    pub id: &'a str,
}

fn imdb(s: &str) -> bool {
    s.strip_prefix("tt").is_some_and(|digits| {
        (7..=12).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
            && digits.bytes().any(|b| b != b'0')
    })
}

fn kind(s: &str) -> Option<&'static str> {
    match s { "series" => Some("series"), "movie" => Some("movie"), _ => None }
}

pub(super) fn public(v: &Value) -> bool {
    v.is_object()
        && ["adult", "isAdult", "is_adult", "nsfw", "restricted", "premium", "requiresAuth",
            "isTrailer", "isPreview", "private", "isLocked", "requiresLogin"]
            .iter().all(|&key| v[key].is_null() || v[key] == false)
        && !["genres", "genre"].iter().any(|&key| {
            let field = &v[key];
            let restricted = |name: &str| name.split([',','/']).any(|s| {
                ["adult", "xxx", "hentai", "pornography"].iter().any(|v| s.trim().eq_ignore_ascii_case(v))
            });
            field.as_str().is_some_and(restricted)
                || field.as_array().is_some_and(|a| a.iter().filter_map(Value::as_str).any(restricted))
        })
        && v.get("available").is_none_or(|f| f == true)
}

impl<'a> Work<'a> {
    pub fn parse(path: &'a str) -> Result<Self> {
        let (kind_name, id) = path.split_once('/').ok_or(Failure::Permission)?;
        Self::new(kind_name,id)
    }

    pub fn new(kind_name: &str, id: &'a str) -> Result<Self> {
        let kind = kind(kind_name).ok_or(Failure::Permission)?;
        if !imdb(id) { return Err(Failure::Permission); }
        Ok(Self { kind, id })
    }

    fn book(self, title: &str) -> BookItem {
        BookItem {
            key: format!("{CATALOG}/{}/{}", self.kind, self.id),
            title: title.into(), cover_url: None, author: None,
        }
    }

    pub fn load(self) -> Result<Value> {
        let path = format!("/meta/{}/{}.json", self.kind, self.id);
        let mut root = json(&fetch(CATALOG,&path)?)?;
        let data = root["meta"].take();
        if !data.is_object() { return Err(Failure::Removed); }
        if data["id"] != self.id || data["type"] != self.kind
            || data.get("imdb_id").is_some_and(|v| !v.is_null() && v != self.id)
        { return Err(Failure::Stale); }
        if !public(&data) { return Err(Failure::Permission); }
        Ok(data)
    }

    pub fn details(self) -> Result<BookDetails> {
        let row = self.load()?;
        let item = self.book(text(&row["name"],512).ok_or(Failure::InvalidResponse)?);
        let mut genres = Vec::new();
        for genre in row["genres"].as_array().into_iter().flatten().take(32) {
            if let Some(node) = text(genre,96) && !genres.iter().any(|s| s == node) {
                genres.push(node.to_owned());
            }
        }
        Ok(BookDetails {
            key: item.key, title: item.title, cover_url: None, author: None, genres,
            description: text(&row["description"],8192).map(str::to_owned),
            status: text(&row["status"],64).map(str::to_owned),
        })
    }
}

fn catalog_path(section: &str, page: u32) -> Result<(&'static str, String)> {
    let (k, topic) = section.split_once('-').ok_or(Failure::Unsupported)?;
    let kind = kind(k).ok_or(Failure::Unsupported)?;
    let catalog = match topic {
        "popular" => "imdbRating/",
        "trending" => "top/",
        "drama" => "top/genre=Drama&",
        "action" => "top/genre=Action&",
        "comedy" => "top/genre=Comedy&",
        "thriller-crime" => "top/genre=Thriller&",
        "sci-fi-fantasy" => "top/genre=Sci-Fi&",
        _ => return Err(Failure::Unsupported),
    };
    if !(1..=1000).contains(&page) { return Err(Failure::InvalidResponse); }
    let skip = (page - 1) * 100;
    Ok((kind,format!("/catalog/{kind}/{catalog}skip={skip}.json")))
}

fn cards(rows: &Value, section: Option<&'static str>) -> Result<BookPage> {
    let rows = rows.as_array().filter(|r| r.len() <= 128).ok_or(Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let mut books = vec![];
    for row in rows {
        if !public(row) { continue; }
        let Some(id) = row["id"].as_str().filter(|id| imdb(id)) else { continue };
        let (kind, title) = match section {
            Some(k) if row["type"] == k => (k, text(&row["name"],512)),
            Some(_) => continue,
            None => {
                let k = match row["qid"].as_str() {
                    Some("tvSeries" | "tvMiniSeries") => "series",
                    Some("featureFilm" | "movie" | "tvMovie" | "short") => "movie",
                    // A suggestion for an episode lacks the parent work identity.
                    _ => continue,
                };
                (k,text(&row["l"],512))
            }
        };
        if let Some(title) = title && seen.insert((kind,id)) {
            books.push(Work { kind, id }.book(title));
        }
    }
    Ok(BookPage { books, has_next_page: section.is_some() && rows.len() == 100 })
}

pub(super) fn list(section: &str, page: u32) -> Result<BookPage> {
    let (kind, path) = catalog_path(section,page)?;
    let data = json(&fetch(CATALOG,&path)?)?;
    let mut result = cards(&data["metas"],Some(kind))?;
    result.has_next_page &= page < 1000 && data["hasMore"] != false;
    Ok(result)
}

pub(super) fn search(q: &str, page: u32) -> Result<BookPage> {
    if page != 1 { return Ok(BookPage { books: vec![], has_next_page: false }); }
    let slug = q.split_whitespace().collect::<Vec<_>>().join("_").to_lowercase();
    if matches!(slug.as_str(), "." | ".." | "") || slug.contains(['/', '\\', '?', '#', '%']) {
        return Err(Failure::InvalidResponse);
    }
    let path = format!("/suggestion/x/{}.json",encode_query_component(&slug));
    cards(&json(&fetch(SUGGEST,&path)?)?["d"],None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_are_paired_and_paged_in_hundreds() {
        assert_eq!(catalog_path("series-drama",3).unwrap().1,
            "/catalog/series/top/genre=Drama&skip=200.json");
        assert_eq!(catalog_path("movie-popular",1).unwrap().1,
            "/catalog/movie/imdbRating/skip=0.json");
    }

    #[test]
    fn episode_game_and_adult_hits_never_become_movies() {
        let rows = serde_json::json!([
            {"id":"tt1234567","l":"River","qid":"tvEpisode"},
            {"id":"tt1234567","l":"River","qid":"videoGame"},
            {"id":"tt1234567","l":"River","qid":"featureFilm","genres":["Adult"]},
            {"id":"tt1234567","l":"River","qid":"tvMiniSeries"}
        ]);
        let page = cards(&rows,None).unwrap();
        assert_eq!(page.books.len(),1);
        assert_eq!(page.books[0].key,format!("{CATALOG}/series/tt1234567"));
    }
}
