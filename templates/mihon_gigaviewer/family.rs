// SPDX-License-Identifier: Apache-2.0
// Keiyoushi GigaViewer.kt, Queries.kt and Dto.kt. Plain, explicitly readable products only.
use super::*;
include!("../mihon_mangathemesia/dated_html.rs");
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/controls.rs");
use base64::Engine;
use serde_json::{Value, json};

const NODE: &str = "databaseId title thumbnailUri firstEpisode { permalink } firstVolume { permalink } latestEpisode { publishedAt } latestVolume { thumbnailUri } likeCount";
const DETAILS: &str = "query Series($id:String!) { series(databaseId:$id) { databaseId title author { name } description thumbnailUri firstEpisode { permalink } firstVolume { permalink } latestVolume { thumbnailUri } episodes:readableProducts(types:[EPISODE],first:0){totalCount} volumes:readableProducts(types:[VOLUME],first:0){totalCount} } }";

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> {
    Some(from_link)
}

pub fn filters() -> Vec<FilterDef> {
    if GROUPS.is_empty() {
        return vec![];
    }
    let options: Vec<_> = GROUPS.iter().map(|g| g.0).collect();
    vec![choice("group", "コレクション", &options)]
}

fn graphql(query: &str, vars: Value) -> Reply<Value> {
    let body = json!({"query":query,"variables":vars}).to_string();
    let mut req = HostHttpRequest::post(format!("{BASE}/graphql"), body);
    req.headers
        .insert("content-type".into(), "application/json".into());
    let mut json: Value =
        serde_json::from_str(&response(http::request(&req)?)?).map_err(|_| INVALID)?;
    if json["errors"].as_array().is_some_and(|v| !v.is_empty()) || !json["data"].is_object() {
        return Err(INVALID.into());
    }
    Ok(json["data"].take())
}

fn id(s: &str) -> Reply<&str> {
    if s.is_empty() || s.len() > 32 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(INVALID.into());
    }
    Ok(s)
}

fn string(v: &Value) -> Reply<&str> {
    v.as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| INVALID.into())
}

fn poster(item: &Value) -> Option<String> {
    cover(
        BASE,
        item["thumbnailUri"]
            .as_str()
            .or(item["latestVolume"]["thumbnailUri"].as_str())
            .map(str::to_owned),
    )
}

fn nodes(list: &mut Value) -> Reply<Vec<Value>> {
    Ok(list["edges"]
        .as_array_mut()
        .ok_or(INVALID)?
        .iter_mut()
        .map(|e| e["node"].take())
        .collect())
}

fn collection(ids: &[&str]) -> Reply<Vec<Value>> {
    let mut out = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for chunk in ids.chunks(12).take(8) {
        let mut types = vec![];
        let mut fields = vec![];
        let mut vars = json!({});
        for (i, item) in chunk.iter().enumerate() {
            let key = format!("id{i}");
            let label = if item.contains(':') {
                item.to_string()
            } else {
                format!("SerialGroup:{item}")
            };
            vars[key.as_str()] =
                Value::String(base64::engine::general_purpose::STANDARD.encode(label));
            types.push(format!("${key}:ID!"));
            fields.push(format!("{key}:node(id:${key}){{...SeriesList}}"));
        }
        let query="query(PARAMS) { ALIASES } fragment SeriesList on Node { ... on SerialGroup {series{edges{node{...Item}}}} ... on Genre {series{edges{node{...Item}}}} } fragment Item on Series { FIELDS }"
            .replace("PARAMS",&types.join(",")).replace("ALIASES",&fields.join(" ")).replace("FIELDS",NODE);
        let mut data = graphql(&query, vars)?;
        for i in 0..chunk.len() {
            let key = format!("id{i}");
            for item in nodes(&mut data[key.as_str()]["series"])? {
                if seen.insert(id(string(&item["databaseId"])?)?.to_owned()) {
                    out.push(item);
                }
            }
        }
    }
    if ids.len() > 96 {
        return Err(LIMIT.into());
    }
    Ok(out)
}

fn tokyo_weekday(reference: &str) -> Reply<&'static str> {
    let instant = utilities::dates(&[reference], None)?
        .into_iter()
        .next()
        .flatten()
        .ok_or(UNSUPPORTED)?;
    let days = (instant + 9 * 3_600_000).div_euclid(86_400_000);
    // 1970-01-01 was Thursday.
    Ok([
        "thursday",
        "friday",
        "saturday",
        "sunday",
        "monday",
        "tuesday",
        "wednesday",
    ][days.rem_euclid(7) as usize])
}

fn website(group: &str, latest: bool) -> Reply<BookPage> {
    let (url, selector, title, poster) = match SLUG {
        "comicborder" => (
            format!("{BASE}/"),
            "section.top-series",
            "h3",
            ".top-key-image",
        ),
        "sundaywebevery" => (
            format!("{BASE}/series/yoru-sunday"),
            "ul.webry-series-list li a.webry-series-item-link",
            "h4.series-title",
            "div.thumb-wrapper img",
        ),
        "shonenjumpplus" => (
            format!("{BASE}/series{group}"),
            "ul.series-list li a",
            "h2.series-list-title",
            "div.series-list-thumb img",
        ),
        _ => return Err(UNSUPPORTED.into()),
    };
    let mut books = vec![];
    let (doc, reference) = dated_document(&url)?;
    let schedule;
    let selector = if latest && SLUG == "shonenjumpplus" {
        let day = tokyo_weekday(reference.as_deref().ok_or(UNSUPPORTED)?)?;
        schedule = format!("h2.series-list-date-week.{day} + ul.series-list li a");
        schedule.as_str()
    } else {
        selector
    };
    for row in doc.select(selector)? {
        let href = if SLUG == "comicborder" {
            first(&row, "li.first-episode a, li.this-episode a")?.attr("href")
        } else {
            row.attr("href")
        };
        let key = permalink(&url, &href.ok_or(INVALID)?)?;
        books.push(BookItem {
            key,
            title: first(&row, title)?.text(),
            author: None,
            cover_url: cover(
                &url,
                row.select_first(poster)?.and_then(|n| n.attr("data-src")),
            ),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn permalink(base: &str, href: &str) -> Reply<String> {
    let clean = href.split(['?', '#']).next().ok_or(INVALID)?;
    let url = link(base, clean)?;
    let (kind, number) = path(&url)?
        .trim_end_matches('/')
        .split_once('/')
        .ok_or(DENIED)?;
    if !matches!(kind, "episode" | "volume") {
        return Err(DENIED.into());
    }
    id(number)?;
    Ok(url)
}

// A first episode is a public entry point and can change. The database
// ID is the series identity used by both Series and the product lists.
fn series_key(item: &Value) -> Reply<Option<String>> {
    let Some(href) = ["firstEpisode", "firstVolume"].iter().find_map(|field| {
        item[*field]["permalink"]
            .as_str()
            .filter(|v| !v.trim().is_empty())
    }) else {
        return Ok(None);
    };
    permalink(BASE, href)?;
    Ok(Some(format!(
        "{BASE}/{}",
        id(string(&item["databaseId"])?)?
    )))
}

fn latest_first(entries: Vec<Value>) -> Reply<Vec<Value>> {
    // Compare instants, including when serial groups use different offsets.
    let mut timestamps = Vec::with_capacity(entries.len());
    for batch in entries.chunks(64) {
        let dates: Vec<_> = batch
            .iter()
            .map(|row| row["latestEpisode"]["publishedAt"].as_str().unwrap_or(""))
            .collect();
        timestamps.extend(utilities::dates(&dates, None)?);
    }
    if timestamps.len() != entries.len() {
        return Err(INVALID.into());
    }
    let mut ranked: Vec<_> = timestamps.into_iter().zip(entries).collect();
    ranked.sort_by_key(|(date, _)| std::cmp::Reverse(*date));
    Ok(ranked.into_iter().map(|(_, row)| row).collect())
}

pub fn browse(listing: &str, q: &str, page: u32, f: &[FilterValue]) -> Reply<BookPage> {
    // Search and serial group queries return the whole collection.
    if page != 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let mut entries = if !q.is_empty() {
        let query =
            "query Search($keyword:String!){searchSeries(keyword:$keyword){edges{node{FIELDS}}}}"
                .replace("FIELDS", NODE);
        let mut data = graphql(&query, json!({"keyword":q}))?;
        let mut rows = nodes(&mut data["searchSeries"])?;
        rows.sort_by_key(|item| item["firstEpisode"].is_null());
        rows
    } else {
        let ids = if listing == "search" {
            GROUPS
                .iter()
                .find(|v| v.0 == field(f, "group"))
                .or_else(|| GROUPS.first())
                .map(|v| v.1)
                .unwrap_or(DEFAULT)
        } else {
            DEFAULT
        };
        if SLUG == "shonenjumpplus" && ids == ["magazines"] {
            let mut books = vec![];
            for (mid, title) in MAGAZINES {
                let rows = products(mid, "magazine", 1)?;
                if let Some(issue) = rows.first() {
                    books.push(BookItem {
                        key: format!("{BASE}/magazine/{mid}"),
                        title: title.to_string(),
                        author: None,
                        cover_url: cover(BASE, issue["thumbnail_uri"].as_str().map(str::to_owned)),
                    });
                }
            }
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        if ids.is_empty() || matches!(SLUG, "comicborder" | "shonenjumpplus") {
            return website(ids.first().copied().unwrap_or(""), listing == "latest");
        }
        collection(ids)?
    };
    if listing == "popular" {
        entries.sort_by_key(|v| std::cmp::Reverse(v["likeCount"].as_u64().unwrap_or(0)));
    }
    if listing == "latest" {
        entries = latest_first(entries)?;
    }
    let mut books = vec![];
    for item in entries {
        let Some(key) = series_key(&item)? else {
            continue;
        };
        books.push(BookItem {
            key,
            title: string(&item["title"])?.into(),
            author: None,
            cover_url: poster(&item),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn series(key: &str) -> Reply<Value> {
    let route = path(key)?;
    // Saved episode/volume links and website-only lists still need a series lookup.
    let number = if let Ok(saved) = id(route) {
        saved.to_owned()
    } else {
        if !route.starts_with("episode/") && !route.starts_with("volume/") {
            return Err(DENIED.into());
        }
        first(&document(key)?, "script.js-valve")?
            .attr("data-giga_series")
            .ok_or(INVALID)?
    };
    let mut data = graphql(DETAILS, json!({"id":id(&number)?}))?;
    if data["series"]["databaseId"] != number {
        return Err(DENIED.into());
    }
    Ok(data["series"].take())
}

fn magazine(key: &str) -> Option<(&'static str, &'static str)> {
    MAGAZINES
        .iter()
        .find(|(mid, _)| key == format!("{BASE}/magazine/{mid}"))
        .copied()
}

pub fn details(key: &str) -> Reply<BookDetails> {
    if let Some((mid, title)) = magazine(key) {
        let issues = products(mid, "magazine", 1)?;
        let image = issues
            .first()
            .and_then(|v| v["thumbnail_uri"].as_str())
            .map(str::to_owned);
        return Ok(BookDetails {
            key: key.into(),
            title: title.into(),
            cover_url: cover(key, image),
            description: None,
            genres: vec![],
            status: None,
            author: None,
        });
    }
    series_details(key, &series(key)?)
}

fn series_details(key: &str, item: &Value) -> Reply<BookDetails> {
    Ok(BookDetails {
        key: key.into(),
        title: string(&item["title"])?.into(),
        cover_url: poster(item),
        description: item["description"].as_str().map(str::to_owned),
        genres: vec![],
        status: None,
        author: item["author"]["name"].as_str().map(str::to_owned),
    })
}

fn products(aggregate: &str, kind: &str, count: usize) -> Reply<Vec<Value>> {
    let aggregate = id(aggregate)?;
    if count == 0 {
        return Ok(vec![]);
    }
    let mut rows = vec![];
    let mut offsets = 0usize;
    let mut first_size = None;
    let archive = kind == "magazine" && count > 1;
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..8 {
        let url = format!(
            "{BASE}/api/viewer/pagination_readable_products?type={kind}&aggregate_id={aggregate}&sort_order=desc&offset={offsets}"
        );
        let batch: Vec<Value> = serde_json::from_str(&get(&url)?).map_err(|_| INVALID)?;
        let size = batch.len();
        if size == 0 {
            return Ok(rows);
        }
        let short = archive && size < *first_size.get_or_insert(size);
        offsets = offsets
            .checked_add(size)
            .filter(|v| *v <= 1600)
            .ok_or(LIMIT)?;
        let previous = rows.len();
        for item in batch {
            let key = id(string(&item["readable_product_id"])?)?;
            if !seen.insert(key.to_owned()) {
                return Err(INVALID.into());
            }
            rows.push(item);
            if !archive && rows.len() == count {
                return Ok(rows);
            }
        }
        if short {
            return Ok(rows);
        }
        if rows.len() == previous {
            return Err(INVALID.into());
        }
    }
    Err(LIMIT.into())
}

fn readable(v: &Value) -> bool {
    v["purchase_info"]["can_read"] == true
        && v["purchase_info"]["unavailable"] == false
        && (SLUG != "zenon" || !v["status"].is_null())
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let issue = magazine(key);
    let mut entries = vec![];
    let names = if let Some((mid, title)) = issue {
        entries.extend(
            products(mid, "magazine", 1600)?
                .into_iter()
                .map(|v| ("magazine", v)),
        );
        series_names(Some(title.into()), [])
    } else {
        let item = series(key)?;
        let aggregate = id(string(&item["databaseId"])?)?;
        for (kind, list) in [("episode", "episodes"), ("volume", "volumes")] {
            let count = item[list]["totalCount"]
                .as_u64()
                .filter(|n| *n <= 1600)
                .ok_or(LIMIT)?;
            if entries.len() + count as usize > 1600 {
                return Err(LIMIT.into());
            }
            entries.extend(
                products(aggregate, kind, count as usize)?
                    .into_iter()
                    .map(|v| (kind, v)),
            );
        }
        series_names(item["title"].as_str().map(str::to_owned), [])
    };
    let mut rows = vec![];
    for (expected, item) in entries.into_iter().rev().filter(|(_, v)| readable(v)) {
        let url = string(&item["viewer_uri"])?;
        let viewer = url.split(['?', '#']).next().ok_or(INVALID)?;
        let (kind, number) = path(viewer)?
            .trim_end_matches('/')
            .split_once('/')
            .ok_or(INVALID)?;
        let cid = id(string(&item["readable_product_id"])?)?;
        if kind != expected || number != cid {
            return Err(DENIED.into());
        }
        let title = string(&item["title"])?;
        let title = issue
            .and_then(|(_, prefix)| title.strip_prefix(prefix))
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or(title);
        let mut row = chapter(
            format!("{BASE}/{kind}/{cid}?work={}", path(key)?),
            if kind == "volume" {
                format!("(Volume) {title}")
            } else {
                title.into()
            },
        )?;
        row.series = names.clone();
        row.date_upload = item["display_open_at"]
            .as_str()
            .and_then(|s| utilities::date(s).ok());
        rows.push(row);
    }
    Ok(rows)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    // The shared reader rechecks public work membership before calling this.
    let (url, _) = key.split_once("?work=").ok_or(DENIED)?;
    let (kind, number) = path(url)?.split_once('/').ok_or(DENIED)?;
    if !matches!(kind, "episode" | "volume" | "magazine") {
        return Err(DENIED.into());
    }
    id(number)?;
    let doc = document(url)?;
    let raw = first(&doc, "script#episode-json")?
        .attr("data-value")
        .ok_or(INVALID)?;
    let data: Value = serde_json::from_str(&raw).map_err(|_| INVALID)?;
    let plan = &data["readableProduct"]["pageStructure"];
    if plan.is_null() || plan["choJuGiga"].as_str().is_none_or(|v| v == "baku") {
        return Err(DENIED.into());
    }
    let mut pages = vec![];
    for entry in plan["pages"].as_array().ok_or(INVALID)? {
        if kind != "magazine" && entry["type"] != "main" {
            continue;
        }
        let Some(src) = entry["src"].as_str() else {
            continue;
        };
        if pages.len() >= 512 {
            return Err(LIMIT.into());
        }
        pages.push(absolute(url, src)?);
    }
    Ok(pages)
}

fn from_link(url: &str) -> Reply<BookDetails> {
    if path(url)?.starts_with("magazine/") {
        if MAGAZINES.is_empty() {
            return Err(UNSUPPORTED.into());
        }
        if magazine(url).is_some() {
            return details(url);
        }
        let mid = first(&document(url)?, ".js-readable-products-pagination")?
            .attr("data-aggregate-id")
            .ok_or(INVALID)?;
        if !MAGAZINES.iter().any(|v| v.0 == mid) {
            return Err(DENIED.into());
        }
        return details(&format!("{BASE}/magazine/{mid}"));
    }
    let item = series(url)?;
    let key = series_key(&item)?.ok_or(INVALID)?;
    series_details(&key, &item)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_closed_and_paid_products_are_excluded() {
        assert!(!readable(&json!({})));
        assert!(!readable(
            &json!({"purchase_info":{"can_read":false,"unavailable":false}})
        ));
        assert!(!readable(
            &json!({"purchase_info":{"can_read":true,"unavailable":true}})
        ));
        assert!(readable(
            &json!({"status":{},"purchase_info":{"can_read":true,"unavailable":false}})
        ));
    }
}
