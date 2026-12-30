// SPDX-License-Identifier: GPL-3.0-or-later
//! GermanProviders/FilmFrei24. The site looks up a film by its title.
//! Keep its immutable catalog ID and fail when that title isn't unique.
use europe_video::{
    Fail, Programme, Result, Service, Video, decode, format_from_url, get, get_projected, https,
    identifier, text, video,
};
use omnira_cloud_video::renditions;
use omnira_regional_video::media;
use omnira_source_sdk::{
    content::Track,
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
    templates::{media::Edition, playback::Links},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const ROOT: &str = "https://filmfrei24.com";
const CATALOG: &str = "https://filmfrei24.com/beta/api.php?q=catalog&part=core";
const IMG: &str = "https://image.tmdb.org/t/p/";
struct FilmFrei;
type Guest = Video<FilmFrei>;
omnira_source_sdk::export_extended_source!(Guest);

#[derive(Deserialize)]
struct Catalog {
    films: Vec<Film>,
    #[serde(default)]
    top10: Vec<String>,
}

#[derive(Deserialize, PartialEq)]
struct Film {
    id: String,
    t: String,
    title: String,
    soon: u8,
    year: Option<String>,
    votes: Option<u64>,
    card: Option<String>,
    genres: Option<Vec<String>>,
    adult: Option<bool>,
    #[serde(default)]
    quality: Value,
    #[serde(default)]
    lang: Value,
}

fn valid(id: &str) -> bool {
    identifier(id) && id.len() <= 96 && !id.contains('.')
}

fn movie(path: &str) -> Result<&str> {
    path.strip_prefix("film/")
        .filter(|id| valid(id))
        .ok_or(Fail::Permission)
}

fn cover(s: &str) -> Option<String> {
    let path = if let Some(raw) = s.strip_prefix('~') {
        raw.split_once('|')?.0
    } else {
        s.strip_prefix(IMG)?
    };
    let (size, file) = path.split_once('/')?;
    if !identifier(size) || !identifier(file) || !file.ends_with(".jpg") {
        return None;
    }
    Some(format!("{IMG}{path}"))
}

impl Film {
    fn stream(&self, reply: &Value) -> Result<Track> {
        let (url, format) = direct(reply)?;
        let mut track = video("main", "FilmFrei24", url, format)?;
        // The title lookup was matched to this row. A catalogue hint isn't
        // evidence of pixel dimensions, a separate dub or a caption file.
        if let Some(height) = self
            .quality
            .as_str()
            .map(str::trim)
            .filter(|s| s.len() <= 8 && s.bytes().all(|b| b.is_ascii_alphanumeric()))
            .and_then(media::quality)
        {
            track.label = format!("FilmFrei24 · {height}p");
        }
        if let Some(lang) = self.lang.as_str().and_then(media::language)
            && let Some(primary) = lang.split(['-', '_']).next()
            && (2..=3).contains(&primary.len())
            && primary.bytes().all(|b| b.is_ascii_alphabetic())
        {
            track.language = Some(lang.to_owned());
        }
        Ok(track)
    }

    fn available(&self) -> bool {
        self.t == "f"
            && self.soon == 0
            && valid(&self.id)
            && self.adult != Some(true)
            && text(&self.title, 256) == Some(self.title.as_str())
            && !self.title.contains("://")
    }

    fn item(&self) -> BookItem {
        BookItem {
            key: format!("{ROOT}/film/{}", self.id),
            title: self.title.clone(),
            author: None,
            cover_url: self.card.as_deref().and_then(cover),
        }
    }
}

fn catalog() -> Result<Catalog> {
    let data: Catalog = decode(&get_projected(CATALOG, FilmFrei::HOME_FIELDS)?)?;
    if data.films.len() > 8192 {
        return Err(Fail::InvalidResponse);
    }
    Ok(data)
}

fn selected(data: &Catalog, id: &str) -> Result<usize> {
    if !valid(id) {
        return Err(Fail::Permission);
    }
    let n = data
        .films
        .iter()
        .position(|f| f.id == id)
        .ok_or(Fail::Removed)?;
    let current = &data.films[n];
    if !current.available() {
        return Err(Fail::Unavailable);
    }
    let title = current.title.to_lowercase();
    if data.films.iter().enumerate().any(|(i, f)| {
        i != n && f != current && (f.id == id || f.title.trim().to_lowercase() == title)
    }) {
        return Err(Fail::Stale);
    }
    Ok(n)
}

fn selection(id: &str) -> Result<(Film, Value)> {
    let mut data = catalog()?;
    let n = selected(&data, id)?;
    let film = data.films.swap_remove(n);
    drop(data);
    let name = encode_query_component(&film.title);
    let reply: Value = decode(&get(&format!(
        "{ROOT}/beta/api.php?q=play&type=f&id={name}"
    ))?)?;
    if reply["ok"] != true {
        return Err(Fail::Unavailable);
    }
    if reply["id"].as_str() != Some(film.id.as_str())
        || reply["type"] != "f"
        || reply["title"].as_str() != Some(film.title.as_str())
    {
        return Err(Fail::Stale);
    }
    if let (Some(year), Some(sub)) = (film.year.as_deref(), reply["sub"].as_str())
        && year.len() == 4
        && year.bytes().all(|c| c.is_ascii_digit())
        && let Some(date) = sub
            .get(..4)
            .filter(|s| s.bytes().all(|c| c.is_ascii_digit()))
        && date != year
    {
        return Err(Fail::Stale);
    }
    Ok((film, reply))
}

fn direct(reply: &Value) -> Result<(&str, &'static str)> {
    if reply["ready"] != true
        || reply.get("available").is_some_and(|v| v != true)
        || reply["expired"] == true
        || !renditions::direct(reply)
        || [
            "locked",
            "adult",
            "premium",
            "protected",
            "requiresLogin",
            "token",
        ]
        .iter()
        .any(|f| !reply[*f].is_null() && reply[*f] != false)
    {
        return Err(Fail::Unavailable);
    }
    let src = reply["src"]
        .as_str()
        .and_then(https)
        .ok_or(Fail::Unavailable)?;
    let format = format_from_url(src)
        .filter(|f| matches!(*f, "mp4" | "hls" | "webm"))
        .ok_or(Fail::Unavailable)?;
    if src
        .split('?')
        .next()
        .unwrap_or_default()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|s| {
            ["trailer", "preview", "teaser"]
                .iter()
                .any(|t| t.eq_ignore_ascii_case(s))
        })
    {
        return Err(Fail::Unavailable);
    }
    Ok((src, format))
}

fn page(data: &Catalog, section: &str, query: Option<&str>, n: u32) -> BookPage {
    let mut rows: Vec<_> = data.films.iter().filter(|f| f.available()).collect();
    if let Some(word) = query {
        let word = word.to_lowercase();
        let terms = word
            .split(|c: char| !c.is_alphanumeric())
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>();
        rows.retain(|f| {
            let title = f.title.to_lowercase();
            title.contains(&word) || (!terms.is_empty() && terms.iter().all(|t| title.contains(t)))
        });
        rows.sort_by_key(|f| std::cmp::Reverse(f.votes.unwrap_or_default()));
    } else if section == "popular" {
        let by_id: BTreeMap<_, _> = rows.iter().map(|&f| (f.id.as_str(), f)).collect();
        rows = data
            .top10
            .iter()
            .take(10)
            .filter_map(|k| by_id.get(k.strip_prefix("f:")?).copied())
            .collect();
    } else if section != "films" {
        let genre = FilmFrei::SECTIONS
            .iter()
            .find(|(id, _)| *id == section)
            .map(|(_, g)| *g);
        rows.retain(|f| f.genres.iter().flatten().any(|v| Some(v.as_str()) == genre));
    }
    let mut seen = BTreeSet::new();
    let mut books: Vec<_> = rows
        .into_iter()
        .filter(|f| seen.insert(&f.id))
        .skip((n as usize - 1) * 72)
        .take(73)
        .map(Film::item)
        .collect();
    let has_next_page = books.len() > 72;
    books.truncate(72);
    BookPage {
        books,
        has_next_page,
    }
}

impl Service for FilmFrei {
    const VERSION: u32 = 5;
    const ID: &'static str = "org.omnira.de.filmfrei24";
    const NAME: &'static str = "FilmFrei24";
    const LANGUAGE: &'static str = "de";
    const DESCRIPTION: &'static str =
        "Filme nach Beliebtheit und Genre. Nur direkte Wiedergabe nach Auswahl.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[
        ("popular", "Beliebt"),
        ("films", "Filme"),
        ("action", "Action"),
        ("drama", "Drama"),
        ("comedy", "Komödie"),
        ("family", "Familie"),
        ("animation", "Animation"),
        ("thriller", "Thriller"),
        ("documentary", "Dokumentation"),
        ("horror", "Horror"),
    ];
    const HOME_FIELDS: &'static [&'static str] = &[
        "top10",
        "films.t",
        "films.id",
        "films.soon",
        "films.title",
        "films.year",
        "films.genres",
        "films.votes",
        "films.card",
        "films.adult",
        "films.quality",
        "films.lang",
    ];
    const ORIGINS: &'static [&'static str] = &[ROOT];
    const PROVIDER: &'static str = "filmfrei24";
    const RESOLVER: &'static str = ROOT;

    fn browse(section: &str, n: u32) -> Result<BookPage> {
        Ok(page(&catalog()?, section, None, n))
    }

    fn search(encoded: &str, n: u32) -> Result<BookPage> {
        let query = omnira_regional_video::web::form_value(encoded).ok_or(Fail::InvalidResponse)?;
        Ok(page(&catalog()?, "", Some(&query), n))
    }

    fn edition(path: &str) -> Result<Edition<'static>> {
        movie(path)?;
        Ok(Edition::movie())
    }

    fn details(path: &str) -> Result<BookDetails> {
        let (film, reply) = selection(movie(path)?)?;
        let card = film.item();
        Ok(BookDetails {
            key: card.key,
            title: card.title,
            cover_url: reply["poster"].as_str().and_then(cover).or(card.cover_url),
            author: None,
            genres: film
                .genres
                .unwrap_or_default()
                .into_iter()
                .filter(|g| text(g, 96).is_some())
                .take(32)
                .collect(),
            description: reply["desc"]
                .as_str()
                .and_then(|d| text(d, 16_384))
                .map(str::to_owned),
            status: None,
        })
    }

    fn programmes(path: &str) -> Result<Vec<Programme>> {
        let (film, reply) = selection(movie(path)?)?;
        direct(&reply)?;
        Ok(vec![Programme::single(&film.id, &film.title)])
    }

    fn selected(id: &str, series: bool, links: &mut Links) -> Result<()> {
        if series {
            return Err(Fail::Permission);
        }
        let (film, reply) = selection(id)?;
        links.add(film.stream(&reply)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn title_lookup_cannot_pick_a_remake_or_an_unreleased_film() {
        let sample = json!({"id":"x", "t":"f","title":"Test","soon":0});
        let mut data: Catalog = decode(
            &json!({"films":[sample,{"id":"y","t":"f","title":"TEST","soon":1}]}).to_string(),
        )
        .expect("decode the catalog containing a same-title upcoming film");
        assert!(matches!(selected(&data, "x"), Err(Fail::Stale)));
        assert!(matches!(selected(&data, "y"), Err(Fail::Unavailable)));
        data.films.pop();
        assert_eq!(
            selected(&data, "x").expect("select the sole remaining released film"),
            0
        );
        assert!(movie("film/../other").is_err());
        assert!(movie("film/test?x").is_err());
    }

    #[test]
    fn optional_hints_cannot_change_the_file_or_select_another_language() {
        let mut film: Film =
            decode(r#"{"id":"k","t":"f","title":"Test","soon":0,"quality":"720p","lang":"de-AT"}"#)
                .expect("synthetic film");
        let reply = json!({"ready":true,"src":"https://vod.example.org/test.mp4"});
        let track = film.stream(&reply).expect("matched direct film");
        assert_eq!(track.language.as_deref(), Some("de-AT"));
        assert_eq!(track.label, "FilmFrei24 · 720p");
        assert!(track.width.is_none() && track.height.is_none());
        for hint in [
            json!("de/fr"),
            json!("720p / 1080p"),
            json!({"text":"1080p"}),
        ] {
            film.quality = hint.clone();
            film.lang = hint;
            let other = film.stream(&reply).expect("retain the public file");
            assert_eq!(other.key, track.key);
            assert_eq!(other.url, track.url);
            assert_eq!(other.label, "FilmFrei24");
            assert!(other.language.is_none());
        }
    }

    #[test]
    fn only_ready_clear_media_is_proposed() {
        let mut data = json!({"ready":true,"src":"https://vod.example.org/movie.m3u8"});
        assert_eq!(direct(&data).expect("read the ready HLS stream").1, "hls");
        for value in [
            "https://video.example.org/preview.mp4",
            "https://video.example.org/embed",
            "http://video.example.org/video.mp4",
        ] {
            data["src"] = value.into();
            assert!(direct(&data).is_err());
        }
    }
}
