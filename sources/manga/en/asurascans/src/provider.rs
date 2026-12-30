use super::*;
use omnira_source_sdk::simple::encode_query_component as encode;
use serde_json::Value;
include!("../../../../../templates/mihon_mangathemesia/html.rs");
include!("../../../../../templates/mihon_mangathemesia/controls.rs");
include!("../../../../../templates/mihon_english/values.rs");

pub const RELATED: Option<Related> = Some(related);
pub fn direct() -> Option<LinkHandler> {
    Some(details)
}
pub fn filters() -> Vec<FilterDef> {
    vec![
        choice(
            "sort",
            "Order",
            &["Default", "latest", "popular", "rating", "title", "update"],
        ),
        choice("order", "Direction", &["desc", "asc"]),
        choice(
            "status",
            "Status",
            &["All", "ongoing", "completed", "hiatus", "dropped", "axed"],
        ),
        choice("type", "Type", &["All", "manhwa", "manhua", "manga"]),
        FilterDef::Text {
            id: "genres".into(),
            label: "Genres (comma-separated names)".into(),
        },
        choice("role", "Creator role", &["Artist", "Author"]),
        FilterDef::Text {
            id: "creator".into(),
            label: "Creator name".into(),
        },
    ]
}

fn refine(url: &mut String, f: &[FilterValue]) -> Reply<()> {
    let genres = field(f, "genres");
    if !genres.is_empty() {
        let doc = document(&format!("{BASE}/browse"))?;
        let data = props(&doc, &["availableGenres"])?;
        let available = array(&data["availableGenres"])?;
        let mut slugs = vec![];
        for name in genres.split(',').map(str::trim).filter(|v| !v.is_empty()) {
            let genre = available
                .iter()
                .find(|v| {
                    v["name"]
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case(name))
                })
                .ok_or(INVALID)?;
            let slug = id(&genre["slug"])?;
            if !slugs.contains(&slug) {
                slugs.push(slug);
            }
        }
        if !slugs.is_empty() {
            url.push_str(&format!("&genres={}", encode(&slugs.join(","))));
        }
    }
    let creator = field(f, "creator");
    if !creator.is_empty() {
        let api = ORIGINS[1];
        let raw = response_from(http::get(format!("{api}/api/creators"))?, api)?;
        let data: Value = serde_json::from_str(&raw).map_err(|_| INVALID)?;
        let (param, items) = if field(f, "role") == "Author" {
            ("author", "authors")
        } else {
            ("artist", "artists")
        };
        let canonical = array(&data["data"][items])?
            .iter()
            .filter_map(Value::as_str)
            .find(|s| s.eq_ignore_ascii_case(creator))
            .ok_or(INVALID)?;
        url.push_str(&format!("&{param}={}", encode(canonical)));
    }
    Ok(())
}

pub fn browse(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let api = ORIGINS[1];
    let mut url = format!("{api}/api/series?offset={}&limit=20", (n - 1) * 20);
    if !q.is_empty() {
        url.push_str(&format!("&search={}", encode(q)));
    }
    let sort = if listing == "search" {
        field(f, "sort")
    } else {
        listing
    };
    if matches!(sort, "popular" | "latest" | "rating" | "title" | "update") {
        let order = if field(f, "order") == "asc" {
            "asc"
        } else {
            "desc"
        };
        url.push_str(&format!("&sort={sort}&order={order}"));
    }
    for key in ["status", "type"] {
        let s = field(f, key);
        if !matches!(s, "All" | "") {
            url.push_str(&format!("&{key}={}", encode(s)));
        }
    }
    if listing == "search" {
        refine(&mut url, f)?;
    }
    let raw = response_from(http::get(&url)?, api)?;
    let json: Value = serde_json::from_str(&raw).map_err(|_| INVALID)?;
    let meta = json["meta"].as_object().ok_or(INVALID)?;
    let has_next_page = match meta.get("has_more") {
        None => false,
        Some(flag) => flag.as_bool().ok_or(INVALID)?,
    };
    // Asura can return null for no results. A missing payload or a broken
    // page still needs to surface as a provider error, not an empty search.
    let rows = match json.get("data").ok_or(INVALID)? {
        Value::Null => &[][..],
        data => array(data)?,
    };
    let mut books = Vec::new();
    for item in rows {
        let (Ok(slug), Some(title)) = (id(&item["slug"]), item["title"].as_str().map(str::trim))
        else {
            continue;
        };
        if title.is_empty() {
            continue;
        }
        books.push(BookItem {
            key: format!("{BASE}/series/{slug}"),
            title: title.into(),
            author: None,
            cover_url: cover(
                BASE,
                scalar(&item["cover"]).or_else(|| scalar(&item["coverUrl"])),
            ),
        });
    }
    if !rows.is_empty() && books.is_empty() {
        return Err(INVALID.into());
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn unwrap_astro(v: &mut Value) {
    match v {
        Value::Array(values) if values.is_empty() => *v = Value::Null,
        Value::Array(values) if values.len() <= 2 && values[0].is_i64() => {
            *v = values
                .pop()
                .filter(|_| !values.is_empty())
                .unwrap_or(Value::Null);
            unwrap_astro(v);
        }
        Value::Array(values) => values.iter_mut().for_each(unwrap_astro),
        Value::Object(map) => map.values_mut().for_each(unwrap_astro),
        _ => (),
    }
}

fn props(doc: &Node, keys: &[&str]) -> Reply<Value> {
    // A widget can mention "chapters" in its prose or in a counter. Only
    // accept the island with the actual requested properties.
    let selector = keys
        .iter()
        .map(|k| format!("[props*={k}]"))
        .collect::<String>();
    for node in doc.select(&selector)?.into_iter().take(16) {
        let Some(raw) = node.attr("props") else {
            continue;
        };
        let Ok(mut data) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        if keys.iter().all(|k| data.get(*k).is_some()) {
            unwrap_astro(&mut data);
            return Ok(data);
        }
    }
    Err(INVALID.into())
}

fn old_public_slug(slug: &str) -> Option<&str> {
    let (stable, suffix) = slug.rsplit_once('-')?;
    (suffix.len() == 8
        && suffix
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
    .then(|| segment(stable).ok())
    .flatten()
}

fn book(key: &str) -> Reply<Node> {
    let (prefix, slug) = path(key)?
        .trim_end_matches('/')
        .split_once('/')
        .ok_or(INVALID)?;
    if !matches!(prefix, "series" | "comics") {
        return Err(DENIED.into());
    }
    let url = format!("{BASE}/comics/{}", segment(slug)?);
    let res = http::get(local(&url)?)?;
    // Only stale public links may retry once via the canonical slug. Never
    // reinterpret saved series IDs or retry access and rate-limit failures.
    if prefix == "comics"
        && matches!(res.status, 404 | 410)
        && origin(&res.final_url)? == SITE
        && let Some(stable) = old_public_slug(slug)
    {
        let doc = document(&format!("{BASE}/comics/{stable}"))?;
        let route = props(&doc, &["publicUrl", "seriesSlug"])?;
        if id(&route["seriesSlug"])? != stable {
            return Err(DENIED.into());
        }
        return Ok(doc);
    }
    Node::parse(&response(res)?)
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let doc = book(key)?;
    let meta = props(&doc, &["title", "description"])?;
    let route = props(&doc, &["publicUrl"])?;
    let mut genres: Vec<String> = scalar(&meta["type"]).into_iter().collect();
    genres.extend(
        meta["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| scalar(&g["name"])),
    );
    let description = meta["description"]
        .as_str()
        .and_then(|s| Node::parse(s).ok())
        .map(|n| n.text());
    Ok(BookDetails {
        key: format!("{BASE}/series/{}", id(&route["seriesSlug"])?),
        title: required(&meta["title"])?.into(),
        author: scalar(&meta["author"]).or_else(|| scalar(&meta["artist"])),
        cover_url: cover(
            BASE,
            scalar(&meta["coverUrl"]).or_else(|| scalar(&meta["cover"])),
        ),
        genres,
        description,
        status: scalar(&meta["status"]),
    })
}

fn related(key: &str) -> Reply<Vec<BookItem>> {
    let doc = book(key)?;
    let mut list = vec![];
    for heading in doc.select("h2")? {
        if !heading.text().to_lowercase().contains("recommended") {
            continue;
        }
        let html = doc.outer_html();
        let markup = heading.outer_html();
        let Some((_, tail)) = html.split_once(markup.as_str()) else {
            continue;
        };
        if !tail.trim_start().starts_with("<div") {
            continue;
        }
        let section = first(&Node::parse(tail)?, "body > div")?;
        for a in section.select("a[href*='/comics/']")? {
            let url = link(BASE, &a.attr("href").ok_or(INVALID)?)?;
            let slug = path(&url)?
                .trim_end_matches('/')
                .strip_prefix("comics/")
                .ok_or(INVALID)?;
            let name = slug
                .rsplit_once('-')
                .filter(|(_, suffix)| {
                    suffix.len() == 8
                        && suffix
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                })
                .map_or(slug, |(s, _)| s);
            list.push(BookItem {
                key: format!("{BASE}/series/{}", segment(name)?),
                title: first(&a, ".mt-2 span")?.text(),
                author: None,
                cover_url: cover(BASE, a.select_first("img")?.and_then(|img| img.attr("src"))),
            });
        }
    }
    Ok(list)
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let doc = book(key)?;
    let data = props(&doc, &["chapters"])?;
    let mut out = vec![];
    // Empty Astro arrays and a series awaiting its first chapter both
    // deserialize to null. Missing properties were rejected in props().
    if data["chapters"].is_null() {
        return Ok(out);
    }
    for c in array(&data["chapters"])? {
        if ["is_premium", "is_locked"]
            .iter()
            .any(|&k| c.get(k).is_some_and(|v| v.as_bool() != Some(false)))
            || !c["early_access_until"].is_null()
        {
            continue;
        }
        let n = id(&c["number"])?;
        let mut title = format!("Chapter {n}");
        if let Some(s) = c["title"].as_str() {
            title.push_str(&format!(" - {s}"));
        }
        let work = path(key)?;
        let mut row = chapter(format!("{key}/chapter/{n}?work={work}"), title)?;
        row.number = n.parse().ok();
        row.date_upload = c["created_at"]
            .as_str()
            .and_then(|s| utilities::date(s).ok());
        out.push(row);
    }
    out.reverse();
    Ok(out)
}

fn strip_version_query(url: String) -> String {
    match url.split_once("?v=") {
        Some((base, ver)) if !ver.is_empty() && ver.bytes().all(|b| b.is_ascii_digit()) => {
            base.to_owned()
        }
        _ => url,
    }
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let (chapter, work) = key.split_once("?work=").ok_or(DENIED)?;
    let n = segment(chapter.rsplit_once("/chapter/").ok_or(INVALID)?.1)?;
    let route = props(&book(&format!("{BASE}/{work}"))?, &["publicUrl"])?;
    let url = link(BASE, required(&route["publicUrl"])?)?;
    segment(
        path(&url)?
            .trim_end_matches('/')
            .strip_prefix("comics/")
            .ok_or(DENIED)?,
    )?;
    let url = format!("{}/chapter/{n}", url.trim_end_matches('/'));
    let data = props(&document(&url)?, &["pages"])?;
    array(&data["pages"])?
        .iter()
        .map(|p| {
            if !p["tiles"].is_null() {
                return Err(UNSUPPORTED.into());
            }
            Ok(strip_version_query(absolute(&url, required(&p["url"])?)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{old_public_slug, strip_version_query};

    #[test]
    fn rotates_only_valid_public_suffixes() {
        assert_eq!(old_public_slug("novel-1234abcd"), Some("novel"));
        for slug in [
            "novel",
            "novel-1234",
            "novel-ABCD1234",
            "novel-1234abcd1",
            "..-1234abcd",
        ] {
            assert_eq!(old_public_slug(slug), None);
        }
    }

    #[test]
    fn asura_keeps_public_covers_separate_from_chapter_origins() {
        let cdn = "https://cdn.asurascans.com/asura-images/covers/test.webp";
        let local = "https://asurascans.com/covers/test.jpg";
        let cover = |url: &str, modern| super::catalog_cover(super::BASE, Some(url.into()), modern);
        assert_eq!(
            cover(&format!("{cdn}?v=1770499638"), true).as_deref(),
            Some(cdn)
        );
        assert_eq!(cover(local, false).as_deref(), Some(local));
        assert!(cover(cdn, false).is_none());
        assert!(cover(&format!("{cdn}?signature=private"), true).is_none());
        assert!(cover(&cdn.replace("cdn.", "user@cdn."), true).is_none());
        assert!(super::link(super::BASE, cdn).is_err());
    }

    #[test]
    fn strip_version_query_removes_numeric_cache_buster_only() {
        assert_eq!(
            strip_version_query(
                "https://cdn.asurascans.com/asura-images/chapters/demo/1/001.webp?v=1770499638"
                    .into()
            ),
            "https://cdn.asurascans.com/asura-images/chapters/demo/1/001.webp"
        );
        assert_eq!(
            strip_version_query(
                "https://cdn.asurascans.com/asura-images/chapters/demo/1/001.webp".into()
            ),
            "https://cdn.asurascans.com/asura-images/chapters/demo/1/001.webp"
        );
        assert_eq!(
            strip_version_query(
                "https://cdn.asurascans.com/asura-images/chapters/demo/1/001.webp?token=abc".into()
            ),
            "https://cdn.asurascans.com/asura-images/chapters/demo/1/001.webp?token=abc"
        );
    }
}
