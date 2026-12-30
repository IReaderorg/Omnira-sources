// SPDX-License-Identifier: Apache-2.0
// Keiyoushi ArvenScans, ComicLand, Mangauno, ManhwaH and Toongrab.
// Only public collections, including the free subset of Arven's work index.
use super::reader_helpers::cover;
use super::*;
use omnira_source_sdk::simple::encode_query_component as encode;
use serde_json::Value;
include!("../mihon_mangathemesia/controls.rs");

include!("json_search.rs");
pub const RELATED: Option<Related> = match SLUG.as_bytes() {
    b"manhwah" => Some(recommendations),
    _ => None,
};
pub fn direct() -> Option<LinkHandler> {
    Some(direct_series)
}
pub fn filters() -> Vec<FilterDef> {
    match SLUG {
        "arvenscansnet" => vec![
            choice("sort", "Order", &["Latest updates", "New"]),
            named_field("genre", "Genre name (empty search only)"),
        ],
        "comicland" => vec![choice(
            "category",
            "Category (empty search only)",
            &["Popular", "Recommended", "Official", "Ongoing"],
        )],
        "mangauno" => vec![
            FilterDef::Toggle {
                id: "adult".into(),
                label: "Include adult (18+)".into(),
                default: false,
            },
            choice(
                "types",
                "Type",
                &["All", "Manga", "Manhwa", "Manhua", "Webtoon"],
            ),
            choice(
                "statuses",
                "Status",
                &["All", "Ongoing", "Completed", "Hiatus", "Cancelled"],
            ),
            choice(
                "sort",
                "Sort",
                &[
                    "Popularity",
                    "Score",
                    "Latest chapter",
                    "A–Z",
                    "Newest added",
                    "Oldest added",
                ],
            ),
            named_field("yearMin", "From year"),
            named_field("yearMax", "To year"),
            named_field("genres", "Genres (comma-separated names)"),
            named_field("tags", "Tags (comma-separated names)"),
        ],
        "manhwah" => vec![
            choice(
                "sort",
                "Order",
                &["popular", "latest", "rating", "new", "az"],
            ),
            named_field("genres", "Genres (comma-separated names)"),
        ],
        "toongrab" => vec![choice(
            "status",
            "Status",
            &["Any", "Ongoing", "Completed", "Hiatus"],
        )],
        _ => vec![],
    }
}

fn api(route: &str) -> Reply<Value> {
    let url = format!("{API}/{route}");
    let host = origin(&url)?;
    if !ORIGINS.contains(&host) {
        return Err(DENIED.into());
    }
    let raw = response_from(http::get(&url)?, host)?;
    serde_json::from_str(&raw).map_err(|_| INVALID.into())
}

fn required(v: &Value) -> Reply<&str> {
    v.as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| INVALID.into())
}
fn array(v: &Value) -> Reply<&[Value]> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| INVALID.into())
}
fn segment(s: &str) -> Reply<&str> {
    if s.is_empty()
        || s.len() > 160
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        || matches!(s, "." | "..")
    {
        return Err(INVALID.into());
    }
    Ok(s)
}
fn scalar(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned).or_else(|| {
        v.as_number()
            .map(|n| n.to_string().trim_end_matches(".0").to_owned())
    })
}
fn id(v: &Value) -> Reply<String> {
    Ok(segment(&scalar(v).ok_or(INVALID)?)?.into())
}
fn labels(v: &Value) -> Vec<String> {
    if SLUG == "mangauno"
        && let Some(encoded) = v.as_str()
    {
        return serde_json::from_str::<Vec<String>>(encoded).unwrap_or_default();
    }
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            item.as_str()
                .or(item["name"].as_str())
                .or(item["name_en"].as_str())
        })
        .map(str::to_owned)
        .collect()
}

fn title(v: &Value) -> Reply<String> {
    if SLUG == "mangauno"
        && let Some(s) = v["english_title"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    {
        return Ok(s.into());
    }
    Ok(required(&v["title"])?.to_owned())
}
fn poster(v: &Value) -> Option<String> {
    if SLUG == "arvenscansnet" {
        let url = absolute(API, v["cover_url"].as_str()?).ok()?;
        return (origin(&url).ok()? == API).then_some(url);
    }
    if SLUG == "mangauno" {
        let path = v["cover"].as_str()?.strip_prefix('/')?;
        let url = format!("https://xz7.fstr-cdn.com/{path}");
        return (origin(&url).ok()? == "https://xz7.fstr-cdn.com").then_some(url);
    }
    let raw = match SLUG {
        "toongrab" => v["coverUrl"].as_str(),
        "manhwah" => v["cover_image"].as_str(),
        "comicland" => v["cover_url"].as_str(),
        _ => None,
    };
    cover(BASE, raw.map(str::to_owned))
}

pub fn browse(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let term = encode(q);
    let offset = (n - 1) * 20;
    let route = match (SLUG, listing) {
        ("arvenscansnet", "popular") => "works/most-read?limit=20".into(),
        ("arvenscansnet", "search") if term.is_empty() && !field(f, "genre").is_empty() => {
            arven_genre(field(f, "genre"), n)?
        }
        ("arvenscansnet", _) => {
            let sort = if listing == "search" && field(f, "sort") == "New" {
                ""
            } else {
                "sort=updated&"
            };
            let term = if term.is_empty() {
                String::new()
            } else {
                format!("search={term}&")
            };
            format!("works?{sort}{term}page={n}&limit=24")
        }
        ("comicland", "popular") => format!("comics/popular?offset={offset}&limit=20"),
        ("comicland", "latest") => format!("comics?offset={offset}&limit=20&status=ongoing"),
        ("comicland", "search") if term.is_empty() => match field(f, "category") {
            "Recommended" => format!("comics?offset={offset}&limit=20"),
            "Official" => format!("comics/official?offset={offset}&limit=20"),
            "Ongoing" => format!("comics?offset={offset}&limit=20&status=ongoing"),
            _ => format!("comics/popular?offset={offset}&limit=20"),
        },
        ("comicland", _) => format!("comic/search?q={term}&offset={offset}&limit=20"),
        ("mangauno", "search") => uno_route(n, &term, f)?,
        ("mangauno", _) => format!("list/{listing}?page={n}&limit=24"),
        ("manhwah", _) => {
            let sort = match (listing, field(f, "sort")) {
                ("latest", _) => "latest",
                ("search", s @ ("rating" | "latest" | "az" | "new")) => s,
                _ => "popular",
            };
            let mut route = format!("comics?page={n}&limit=24&sort={sort}");
            if !term.is_empty() {
                route.push_str(&format!("&search={term}"));
            }
            if listing == "search" && !field(f, "genres").is_empty() {
                let names = matching_names(&api("genres")?["data"], field(f, "genres"), true)?;
                route.push_str(&format!("&genres={names}"));
            }
            route
        }
        ("toongrab", "popular") => format!("manga/browse?page={n}&sort=Most%20Popular"),
        ("toongrab", "latest") => format!("manga/browse?page={n}"),
        ("toongrab", _) => {
            let mut route = format!("manga/browse?search={term}&page={n}");
            let status = field(f, "status");
            if matches!(status, "Ongoing" | "Completed" | "Hiatus") {
                route.push_str(&format!("&status={status}"));
            }
            route
        }
        _ => return Err(UNSUPPORTED.into()),
    };
    let data = api(&route)?;
    if SLUG == "arvenscansnet" {
        check_page(&data["meta"], "current_page", u64::from(n))?;
    } else if SLUG == "manhwah" {
        check_page(&data["meta"], "page", u64::from(n))?;
    }
    let payload = &data["data"];
    let list = if SLUG == "comicland" {
        // Both collection names are optional for a valid empty result.
        let page = payload.as_object().ok_or(INVALID)?;
        match ["list", "items"]
            .iter()
            .filter_map(|name| page.get(*name))
            .find(|v| !v.is_null())
        {
            Some(rows) => array(rows)?,
            None => &[][..],
        }
    } else {
        array(payload)?
    };
    let mut books = vec![];
    let identity = if SLUG == "manhwah" { "id" } else { "slug" };
    for item in list {
        let (Ok(slug), Ok(name)) = (id(&item[identity]), title(item)) else {
            continue;
        };
        if name.trim().is_empty() {
            continue;
        }
        books.push(BookItem {
            key: format!("{BASE}/{PREFIX}/{slug}"),
            title: name,
            author: None,
            cover_url: poster(item),
        });
    }
    if !list.is_empty() && books.is_empty() {
        return Err(INVALID.into());
    }
    // The server's page size includes rows we could not display.
    let has_next_page = match SLUG {
        "comicland" => data["data"]["has_more"]
            .as_bool()
            .unwrap_or(list.len() == 20),
        "toongrab" => data["totalPages"]
            .as_u64()
            .is_some_and(|t| t > u64::from(n)),
        "mangauno" => list.len() >= 24,
        _ => data["meta"]["total_pages"]
            .as_u64()
            .is_some_and(|t| t > u64::from(n)),
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn check_page(meta: &Value, field: &str, expected: u64) -> Reply<()> {
    if let Some(value) = meta.get(field)
        && value.as_u64().or_else(|| value.as_str()?.parse().ok()) != Some(expected)
    {
        return Err(INVALID.into());
    }
    Ok(())
}

fn series(key: &str) -> Reply<String> {
    let route = path(key)?.trim_end_matches('/');
    let (prefix, name) = route.split_once('/').ok_or(DENIED)?;
    if prefix != PREFIX {
        return Err(DENIED.into());
    }
    let slug = segment(name)?;
    if SLUG == "arvenscansnet" {
        id(&api(&format!("resolve/work/{slug}"))?["work_id"])
    } else {
        Ok(slug.into())
    }
}

fn detail(slug: &str) -> Reply<Value> {
    let result = match SLUG {
        "arvenscansnet" => api(&format!("works/{slug}"))?,
        "comicland" => api(&format!("comic/detail?slug={slug}"))?["data"].take(),
        "mangauno" | "toongrab" => api(&format!("manga/{slug}"))?,
        "manhwah" => api(&format!("comics/{slug}"))?["data"].take(),
        _ => return Err(UNSUPPORTED.into()),
    };
    // Some responses omit an identity. A supplied identity must belong to
    // the requested work before its details or chapters can enter the library.
    let returned = match SLUG {
        "arvenscansnet" | "manhwah" => result.get("id"),
        "mangauno" => result["manga"].get("slug"),
        _ => result.get("slug"),
    };
    if let Some(actual) = returned
        && id(actual)? != slug
    {
        return Err(DENIED.into());
    }
    Ok(result)
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let slug = series(key)?;
    let result = detail(&slug)?;
    let item = if SLUG == "mangauno" {
        &result["manga"]
    } else {
        &result
    };
    let mut genres = if SLUG == "arvenscansnet" {
        labels(&api(&format!("works/{slug}/genres"))?["data"])
    } else {
        labels(&item["genres"])
    };
    genres.extend(labels(&item["tags"]));
    if matches!(SLUG, "mangauno" | "toongrab" | "manhwah")
        && let Some(kind) = item["type"].as_str()
        && !kind.is_empty()
        && !genres.iter().any(|s| s.eq_ignore_ascii_case(kind))
    {
        genres.insert(0, kind.to_owned());
    }
    let authors = labels(&item["authors"]).join(", ");
    Ok(BookDetails {
        key: key.into(),
        title: title(item)?,
        cover_url: poster(item),
        author: item["author"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| (!authors.is_empty()).then_some(authors)),
        genres,
        description: item["description"]
            .as_str()
            .or(item["synopsis"].as_str())
            .map(str::to_owned),
        status: item["status"].as_str().map(str::to_owned),
    })
}

fn chapter_data(slug: &str) -> Reply<Vec<Value>> {
    if matches!(SLUG, "arvenscansnet" | "toongrab") {
        let mut rows = vec![];
        let mut seen = std::collections::BTreeSet::new();
        for page in 1..=8 {
            let (mut data, field, count) = if SLUG == "toongrab" {
                let tail = if page == 1 {
                    String::new()
                } else {
                    format!("&page={page}")
                };
                let data = api(&format!("manga/{slug}/chapters?limit=100{tail}"))?;
                let total = data["totalPages"].as_u64().ok_or(INVALID)?;
                (data, "chapters", total)
            } else {
                let data = api(&format!(
                    "works/{slug}/chapters?page={page}&limit=100&order=desc"
                ))?;
                check_page(&data["meta"], "current_page", page)?;
                let total = data["meta"]["total_pages"].as_u64().ok_or(INVALID)?;
                (data, "data", total)
            };
            let batch = data[field].as_array_mut().ok_or(INVALID)?;
            let identity = if SLUG == "toongrab" {
                "chapterNumber"
            } else {
                "id"
            };
            let previous = seen.len();
            for entry in batch.iter() {
                if let Ok(key) = id(&entry[identity]) {
                    seen.insert(key);
                }
            }
            if page > 1 && !batch.is_empty() && previous == seen.len() {
                return Err(INVALID.into());
            }
            rows.append(batch);
            if page >= count {
                return Ok(rows);
            }
        }
        return Err(LIMIT.into());
    }
    let mut data = detail(slug)?;
    if SLUG == "comicland" && data.is_object() && data["chapters"].is_null() {
        return Ok(Vec::new());
    }
    let mut rows = std::mem::take(data["chapters"].as_array_mut().ok_or(INVALID)?);
    if SLUG == "manhwah"
        && rows.is_empty()
        && let Some(raw) = data["raw_chapters"].as_array_mut()
    {
        for c in raw.iter_mut() {
            let Some(object) = c.as_object_mut() else {
                return Err(INVALID.into());
            };
            object.insert("source_group_name".into(), Value::String("Raw".into()));
        }
        rows.append(raw);
    }
    Ok(rows)
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let slug = series(key)?;
    let mut rows = vec![];
    for c in chapter_data(&slug)? {
        if SLUG == "arvenscansnet" && c["coins"].as_u64() != Some(0) {
            continue;
        }
        let number = scalar(
            &c[match SLUG {
                "comicland" => "chapter_index",
                "toongrab" => "chapterNumber",
                _ => "chapter_number",
            }],
        );
        let n = number.as_deref().unwrap_or("");
        let target = match SLUG {
            "arvenscansnet" => format!("reader/{}?work={}", id(&c["id"])?, path(key)?),
            "comicland" => format!("comic/{slug}/chapter/{}", segment(n)?),
            "mangauno" => format!("r/{slug}/{}", id(&c["id"])?),
            "manhwah" => format!("chapter-detail/{}", id(&c["id"])?),
            "toongrab" => format!("manga/{slug}/chapter-{}", segment(n)?),
            _ => return Err(UNSUPPORTED.into()),
        };
        let mut title = if n.is_empty() || SLUG == "comicland" {
            String::new()
        } else {
            format!("Chapter {n}")
        };
        if SLUG == "mangauno"
            && let Some(volume) = c["volume"].as_u64()
        {
            if !title.is_empty() {
                title.push_str(" - ");
            }
            title.push_str(&format!("Vol. {volume}"));
        }
        if SLUG != "manhwah"
            && let Some(extra) = c["title"].as_str().filter(|s| !s.is_empty())
        {
            if !title.is_empty() {
                title.push_str(" - ");
            }
            title.push_str(extra);
        }
        if title.is_empty() {
            title = "Chapter".into();
        }
        let mut row = chapter(format!("{BASE}/{target}"), title)?;
        row.number = n.parse().ok();
        row.volume = c["volume"].as_u64().and_then(|n| u32::try_from(n).ok());
        row.scanlator = c["source_group_name"]
            .as_str()
            .or(c["source"].as_str())
            .map(str::to_owned);
        row.date_upload = c["created_at"]
            .as_str()
            .or(c["createdAt"].as_str())
            .or(c["published_at"].as_str())
            .and_then(|s| utilities::date(s).ok());
        rows.push(row);
    }
    if SLUG == "manhwah" {
        rows.sort_by(|a, b| {
            a.number
                .unwrap_or_default()
                .total_cmp(&b.number.unwrap_or_default())
        });
    } else if SLUG != "comicland" {
        rows.reverse();
    }
    Ok(rows)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let raw = if SLUG == "arvenscansnet" {
        key.split_once("?work=").ok_or(DENIED)?.0
    } else {
        key
    };
    let parts: Vec<_> = path(raw)?.split('/').map(segment).collect::<Reply<_>>()?;
    let mut urls = vec![];
    match (SLUG, parts.as_slice()) {
        ("arvenscansnet", ["reader", cid]) => {
            let data = api(&format!("chapters/{cid}"))?;
            for v in array(&data["images"])? {
                urls.push(absolute(API, required(v)?)?);
            }
        }
        ("comicland", ["comic", slug, "chapter", index]) => {
            let data = api(&format!("chapter/pages_by_index?slug={slug}&index={index}"))?;
            for v in array(&data["data"]["pages"])? {
                urls.push(absolute(key, required(v)?)?);
            }
        }
        ("mangauno", ["r", _, cid]) => {
            let data = api(&format!("chapter/{cid}"))?;
            let count = data["chapter"]["page_count"]
                .as_u64()
                .filter(|n| *n <= 512)
                .ok_or(INVALID)?;
            for n in 1..=count {
                urls.push(format!("{API}/chapter/{cid}/page/{n}"));
            }
        }
        ("manhwah", ["chapter-detail", cid]) => {
            let data = api(&format!("chapters/{cid}"))?;
            // Numeric strings and numbers denote the same page position. Never
            // sort an unparseable position ahead of the first page.
            let mut ordered = Vec::new();
            for page in array(&data["data"]["pages"])? {
                let value = &page["page_order"];
                let position = value
                    .as_u64()
                    .or_else(|| value.as_str()?.parse::<u64>().ok())
                    .ok_or(INVALID)?;
                ordered.push((position, required(&page["image_url"])?));
            }
            ordered.sort_by_key(|(position, _)| *position);
            for (_, src) in ordered {
                urls.push(link(key, src)?);
            }
        }
        ("toongrab", ["manga", slug, chapter]) => {
            let number = chapter.strip_prefix("chapter-").ok_or(INVALID)?;
            let data = api(&format!("manga/{slug}/chapter/{number}"))?;
            for v in array(&data["images"])? {
                urls.push(absolute(key, required(v)?)?);
            }
        }
        _ => return Err(DENIED.into()),
    }
    Ok(urls)
}
