// SPDX-License-Identifier: Apache-2.0
// Keiyoushi MangaKSource.kt, Dto.kt, Filters.kt and ToonTop.kt.
use super::*;
include!("../mihon_mangathemesia/catalog_filters.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");
use serde_json::Value;

pub const RELATED: Option<Related> = Some(related);

pub fn direct() -> Option<LinkHandler> {
    Some(from_link)
}

type SelectOptions = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const SELECTS: &[SelectOptions] = &[
    (
        "sort",
        "Sort by",
        &[
            ("Best Match", ""),
            ("Most Followed", "popular"),
            ("Latest Updated", "latest"),
            ("Recently Added", "newest"),
            ("Highest Rating", "rating"),
            ("Most Viewed Today", "views_today"),
            ("Most Viewed in 7 Days", "views_7days"),
            ("Most Viewed in 30 Days", "views_30days"),
            ("Most Viewed of All Time", "views"),
            ("Most Bookmarks", "bookmarks"),
            ("Most Discussed", "comments"),
            ("Most Reviews", "reviews"),
            ("Most Chapters", "chapters"),
        ],
    ),
    (
        "content_rating",
        "Content rating",
        &[
            ("Any", ""),
            ("Safe", "safe"),
            ("Suggestive", "suggestive"),
            ("Erotica", "erotica"),
            ("Pornographic", "pornographic"),
        ],
    ),
    (
        "status",
        "Status",
        &[
            ("Any", ""),
            ("Ongoing", "ongoing"),
            ("Completed", "completed"),
        ],
    ),
    (
        "type",
        "Type",
        &[
            ("Any", ""),
            ("Manga", "manga"),
            ("Manhwa", "manhwa"),
            ("Manhua", "manhua"),
        ],
    ),
    (
        "format",
        "Format",
        &[
            ("Any", ""),
            ("Oneshot", "oneshot"),
            ("Adaptation", "adaptation"),
        ],
    ),
    (
        "demographic",
        "Demographics",
        &[
            ("Any", ""),
            ("Boy (Shounen + Seinen)", "shounen,seinen"),
            ("Girl (Shoujo + Josei)", "shoujo,josei"),
            ("Shounen", "shounen"),
            ("Shoujo", "shoujo"),
            ("Seinen", "seinen"),
            ("Josei", "josei"),
        ],
    ),
];

pub fn filters() -> Vec<FilterDef> {
    let mut defs = Vec::new();
    for &(id, label, values) in SELECTS {
        let names: Vec<_> = values.iter().map(|v| v.0).collect();
        defs.push(choice(id, label, &names));
    }
    let tag = if SLUG == "toonilyme" {
        "Tag (without title search)"
    } else {
        "Tag"
    };
    defs.extend([
        input("author", "Author"),
        input("tag", tag),
        input("min_ch", "Min chapters"),
        input("max_ch", "Max chapters"),
    ]);
    defs.extend(catalog_fields("genres", "Include genre", 3));
    defs.extend(catalog_fields("exclude", "Exclude genre", 3));
    defs
}

fn public_genres() -> Reply<Catalog> {
    let body = response_from(http::get(format!("{API}/genres"))?, API)?;
    let data: Value = serde_json::from_str(&body).map_err(|_| INVALID)?;
    let options: Catalog = data["data"]["items"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .take(256)
        .map(|item| {
            Ok((
                string(&item["name"])?.into(),
                component(&item["slug"])?.into(),
            ))
        })
        .collect::<Reply<_>>()?;
    remember(&options);
    Ok(options)
}

fn api(route: &str) -> Reply<Value> {
    let body = response_from(http::get(format!("{API}/titles/{route}"))?, API)?;
    let mut data: Value = serde_json::from_str(&body).map_err(|_| INVALID)?;
    if data["data"].is_null() {
        return Err(INVALID.into());
    }
    Ok(data["data"].take())
}

fn string(value: &Value) -> Reply<&str> {
    value
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| INVALID.into())
}

fn component(value: &Value) -> Reply<&str> {
    let s = string(value)?;
    if s.contains(['/', ':', '?', '#', '\\']) || matches!(s, "." | "..") {
        return Err(INVALID.into());
    }
    Ok(s)
}

fn work_slug(key: &str) -> Reply<&str> {
    let route = path(key)?.trim_end_matches('/');
    match route.strip_prefix("titles/") {
        Some(slug) => slug
            .split_once('-')
            .map(|(_, s)| s)
            .filter(|s| !s.is_empty() && !s.contains('/'))
            .ok_or_else(|| DENIED.into()),
        None if !route.is_empty() && !route.contains('/') => Ok(route),
        _ => Err(DENIED.into()),
    }
}

fn series_key(item: &Value) -> Reply<String> {
    Ok(format!("{BASE}/{}", component(&item["slug"])?))
}

fn slug(text: &str) -> String {
    let cleaned: String = text
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || c.is_whitespace() || *c == '-')
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join("-")
}

pub fn browse(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let mut args = vec![];
    if listing != "search" {
        args.push(if listing == "latest" {
            "sort=latest".into()
        } else {
            "sort=views_today".into()
        });
    }
    args.push(format!("page={n}&limit=24"));
    if !q.is_empty() {
        args.push(format!(
            "q={}",
            encode(&q.chars().take(50).collect::<String>())
        ));
    }
    for name in [
        "sort",
        "content_rating",
        "status",
        "type",
        "demographic",
        "format",
        "tag",
        "author",
        "min_ch",
        "max_ch",
    ] {
        let v = field(f, name);
        if matches!(v, "" | "Any")
            || (name == "sort" && listing != "search")
            || (name == "tag" && SLUG == "toonilyme" && !q.is_empty())
        {
            continue;
        }
        let value = if matches!(name, "tag" | "author") {
            slug(v)
        } else if let Some((_, _, options)) = SELECTS.iter().find(|item| item.0 == name) {
            let &(_, code) = options
                .iter()
                .find(|&&(label, code)| v == label || v == code)
                .ok_or(INVALID)?;
            if code.is_empty() {
                continue;
            }
            code.to_owned()
        } else {
            v.to_owned()
        };
        if value.is_empty() {
            return Err(INVALID.into());
        }
        args.push(format!("{name}={}", encode(&value)));
    }
    let include = selections(f, "genres");
    let mut exclude = selections(f, "exclude");
    exclude.extend(excluded());
    if !include.is_empty() || !exclude.is_empty() {
        let options = public_genres()?;
        let included = wire_values(&include, &options)?;
        let mut excluded = wire_values(&exclude, &options)?;
        excluded.retain(|v| !included.contains(v));
        for (key, values) in [("genres", included), ("exclude", excluded)] {
            if !values.is_empty() {
                args.push(format!("{key}={}", encode(&values.join(","))));
            }
        }
    }
    let data = api(&format!("search?{}", args.join("&")))?;
    let mut books = vec![];
    for row in data["items"].as_array().ok_or(INVALID)? {
        books.push(BookItem {
            key: series_key(row)?,
            title: string(&row["name"])?.into(),
            author: None,
            cover_url: cover(BASE, row["cover"].as_str().map(str::to_owned)),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: data["pagination"]["has_next"].as_bool().ok_or(INVALID)?,
    })
}

mod frames {
    use super::{LIMIT, Node, Reply as ResultOf, Value};
    include!("../mihon_romance/next_frames.rs");
}

fn initial(doc: &Node, name: &str) -> Reply<Value> {
    // A title and a chapter both have pageProps. Match the requested
    // property inside the same object, with no lookup into unrelated cards.
    let key = format!("/pageProps/{name}");
    let mut root = frames::payload(doc, &[key.as_str()])?;
    let item = root["pageProps"][name].take();
    if !item.is_object() {
        return Err(INVALID.into());
    }
    if name == "initialManga"
        && !MATURE
        && matches!(
            item["contentRating"].as_str(),
            Some("erotica" | "pornographic")
        )
    {
        return Err(DENIED.into());
    }
    Ok(item)
}

fn names(row: &Value) -> Vec<String> {
    row.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str().map(str::to_owned))
        .collect()
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let doc = document(&format!("{BASE}/{}", work_slug(key)?))?;
    let item = initial(&doc, "initialManga")?;
    if component(&item["slug"])? != work_slug(key)? {
        return Err(DENIED.into());
    }
    let mut genres = vec![];
    if let Some(kind) = item["type"]["name"]
        .as_str()
        .filter(|s| !matches!(*s, "other" | ""))
    {
        let mut letters = kind.chars();
        if let Some(first) = letters.next() {
            genres.push(format!("{}{}", first.to_uppercase(), letters.as_str()));
        }
    }
    for name in ["demographics", "formats", "genres"] {
        genres.extend(names(&item[name]));
    }
    if omnira_source_sdk::host::settings::get("pref_include_tags").as_deref() == Some("true") {
        genres.extend(names(&item["tags"]));
    }
    let mut seen = std::collections::BTreeSet::new();
    genres.retain(|g| seen.insert(g.to_lowercase()));
    if genres.is_empty() && SLUG == "toonilyme" {
        genres = labels(&doc, "a[href^='/genres/']")?;
    }
    let title = string(&item["name"])?;
    let mut credits = names(&item["authors"]);
    for artist in names(&item["artists"]) {
        if !credits.contains(&artist) {
            credits.push(artist);
        }
    }
    let mut description = vec![];
    if let Some(summary) = item["summary"].as_str().filter(|s| !s.is_empty()) {
        description.push(summary.to_owned());
    }
    let mut alt = names(&item["altNames"]);
    alt.retain(|v| !v.trim().is_empty() && v != title);
    if !alt.is_empty() {
        description.push(alt.join(" · "));
    }
    for (label, key) in [
        ("Released", "releaseDate"),
        ("Content rating", "contentRating"),
    ] {
        if let Some(value) = item[key]
            .as_str()
            .filter(|v| !v.is_empty() && v.len() <= 96)
        {
            description.push(format!("{label}: {value}"));
        }
    }
    let status = item["status"]
        .as_str()
        .and_then(|s| match s.to_lowercase().as_str() {
            "ongoing" => Some("Ongoing".into()),
            "completed" => Some("Completed".into()),
            "hiatus" => Some("On hiatus".into()),
            "cancelled" => Some("Cancelled".into()),
            _ => None,
        });
    Ok(BookDetails {
        key: key.into(),
        title: title.into(),
        author: (!credits.is_empty()).then(|| credits.join(", ")),
        genres,
        status,
        description: (!description.is_empty()).then(|| description.join("\n\n")),
        cover_url: cover(key, item["cover"].as_str().map(str::to_owned)),
    })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let item = initial(
        &document(&format!("{BASE}/{}", work_slug(key)?))?,
        "initialManga",
    )?;
    if component(&item["slug"])? != work_slug(key)? {
        return Err(DENIED.into());
    }
    let id = component(&item["id"])?;
    // The Android implementation adds a wall-clock cache buster. Use the provider's cached response.
    let parent = series_names(
        item["name"].as_str().map(str::to_owned),
        names(&item["altNames"]),
    );
    let data = api(&format!("{id}/chapters"))?;
    data["chapters"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .rev()
        .map(|row| {
            let mut c = chapter(
                format!("{BASE}/{}/{}", work_slug(key)?, component(&row["slug"])?),
                string(&row["name"])?.into(),
            )?;
            c.series = parent.clone();
            c.date_upload = row["updated_at"]
                .as_str()
                .and_then(|v| utilities::date(v).ok());
            Ok(c)
        })
        .collect()
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let data = initial(&document(key)?, "initialChapter")?;
    let plain = data["images"].as_array().filter(|items| !items.is_empty());
    let rows = plain.or_else(|| data["pages"].as_array()).ok_or(INVALID)?;
    if rows.len() > 512 {
        return Err(LIMIT.into());
    }
    rows.iter()
        .map(|row| {
            let url = if plain.is_some() { row } else { &row["url"] };
            absolute(key, string(url)?)
        })
        .collect()
}

fn from_link(url: &str) -> Reply<BookDetails> {
    let mut pieces = path(url)?.split('/');
    let head = pieces.next().ok_or(DENIED)?;
    let slug = if head == "titles" {
        pieces
            .next()
            .and_then(|s| s.split_once('-'))
            .map(|v| v.1)
            .ok_or(DENIED)?
    } else {
        head
    };
    if slug.is_empty() {
        return Err(DENIED.into());
    }
    details(&format!("{BASE}/{slug}"))
}

fn excluded() -> Vec<String> {
    let mut exclude = vec![];
    if let Some(saved) = omnira_source_sdk::host::settings::get("pref_blacklist") {
        let values = serde_json::from_str::<Vec<String>>(&saved).unwrap_or_else(|_| {
            saved
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        });
        exclude.extend(values);
    }
    exclude
}

fn related(key: &str) -> Reply<Vec<BookItem>> {
    let slug = work_slug(key)?;
    let doc = document(&format!("{BASE}/{slug}"))?;
    let item = initial(&doc, "initialManga")?;
    if component(&item["slug"])? != slug {
        return Err(DENIED.into());
    }
    let id = component(&item["id"])?;
    let mut url = format!("{API}/recommendations/{}", encode(id));
    let exclusions = excluded();
    if !exclusions.is_empty() {
        let ids = wire_values(&exclusions, &public_genres()?)?;
        url.push_str(&format!("?exclude={}", encode(&ids.join(","))));
    }
    let body = response_from(http::get(url)?, API)?;
    let data: Value = serde_json::from_str(&body).map_err(|_| INVALID)?;
    data["data"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .map(|row| {
            Ok(BookItem {
                key: series_key(row)?,
                title: string(&row["name"])?.into(),
                author: None,
                cover_url: cover(BASE, row["cover"].as_str().map(str::to_owned)),
            })
        })
        .collect()
}
