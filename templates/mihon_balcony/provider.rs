// SPDX-License-Identifier: Apache-2.0
//! Keiyoushi Balcony / Dto at 79b9d048, anonymous COMIC routes only.
//! The public tenant tag selects the language edition on its fixed origin.
//! No account, adult assertion, client identity or image transformation.
use crate::{SITE, SORT_LABEL, SORTS, TENANT, reader::*};
use omnira_source_sdk::{host::http, simple::encode_query_component as encode};
use std::collections::{BTreeMap, BTreeSet};

const PAGE_SIZE: usize = 100;

fn api(path: &str, body: Option<Value>) -> ResultOf<Value> {
    let url = format!("{SITE}/api/balcony-api-v2/{path}");
    if origin(&url)? != SITE {
        return Err(DENIED.into());
    }
    let mut req = if let Some(payload) = body {
        let mut post = HostHttpRequest::post(&url, payload.to_string());
        post.headers
            .insert("Content-Type".into(), "application/json".into());
        post
    } else {
        HostHttpRequest::get(&url)
    };
    req.use_cookies = false;
    req.allow_redirects = false;
    req.headers
        .insert("Accept".into(), "application/json".into());
    req.headers.insert("x-balcony-id".into(), TENANT.into());
    let res = http::request(&req)?;
    if res.final_url != url {
        return Err(DENIED.into());
    }
    match res.status {
        200 if res.body.len() <= 2 * 1024 * 1024 => {}
        200 => return Err(LIMIT.into()),
        401 | 403 => return Err(DENIED.into()),
        404 => return Err("source.removed".into()),
        429 => return Err("source.rate_limited".into()),
        _ => return Err("source.unavailable".into()),
    }
    let mut payload: Value = serde_json::from_str(&res.body).map_err(|_| BAD)?;
    let data = payload.get_mut("data").ok_or(BAD)?.take();
    if data.is_null() {
        return Err(DENIED.into());
    }
    Ok(data)
}

fn alias(raw: &str) -> ResultOf<&str> {
    if raw.is_empty()
        || raw.len() > 160
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
    {
        return Err(DENIED.into());
    }
    Ok(raw)
}

fn series(path: &str) -> ResultOf<&str> {
    alias(path.strip_prefix("detail/").ok_or(DENIED)?)
}

pub fn validate(path: &str) -> ResultOf<()> {
    series(path).map(|_| ())
}

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Select {
        id: "sort".into(),
        label: SORT_LABEL.into(),
        options: SORTS.into_iter().map(String::from).collect(),
    }]
}

fn thumbnail(card: &Value) -> Option<&str> {
    let entries = card["thumbnails"].as_array()?;
    ["MAIN", "VERTICAL"]
        .into_iter()
        .find_map(|kind| entries.iter().find(|entry| entry["type"] == kind)?["imagePath"].as_str())
}

fn card(row: &Value) -> ResultOf<Option<BookItem>> {
    if (!row["type"].is_null() && row["type"] != "COMIC")
        || row.get("isAdult").is_some_and(|v| v != false)
        || row.get("isEpub").is_some_and(|v| v != false)
    {
        return Ok(None);
    }
    let key = alias(row["alias"].as_str().ok_or(BAD)?)?;
    let mut item = book(
        &format!("detail/{key}"),
        required(&row["title"])?,
        thumbnail(row),
    )?;
    item.author = required(&row["creators"]).ok().map(String::from);
    Ok(Some(item))
}

fn cards<'a>(rows: impl IntoIterator<Item = &'a Value>, more: bool) -> ResultOf<BookPage> {
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for row in rows {
        if let Some(item) = card(row)? {
            if !seen.insert(item.key.clone()) {
                return Err(BAD.into());
            }
            books.push(item);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

// The tab is authoritative for order and membership. A fresh ID lookup is
// followed by one read-only card query for the requested window only.
fn tab(sort: &str, n: u32) -> ResultOf<BookPage> {
    let ids = api(&format!("contents/tab/genre/COMIC?sort={sort}"), None)?;
    let all = ids.as_array().ok_or(BAD)?;
    let start = (n as usize - 1) * PAGE_SIZE;
    let offered = all
        .iter()
        .skip(start)
        .take(PAGE_SIZE)
        .map(|id| id.as_u64().filter(|id| *id > 0).ok_or(BAD))
        .collect::<Result<Vec<_>, _>>()?;
    if offered.is_empty() {
        return cards([], false);
    }
    let payload = serde_json::json!({
        "contentsIds": offered.iter().map(u64::to_string).collect::<Vec<_>>().join(","),
        "contentsThumbnailType":"MAIN",
        "contentsType":"COMIC"
    });
    let data = api("contents/tab/details", Some(payload))?;
    let mut by_id = BTreeMap::new();
    for row in array(&data)? {
        let id = row["id"].as_u64().ok_or(BAD)?;
        if by_id.insert(id, row).is_some() {
            return Err(BAD.into());
        }
    }
    let ordered = offered
        .iter()
        .map(|key| by_id.remove(key).ok_or(BAD))
        .collect::<Result<Vec<_>, _>>()?;
    if !by_id.is_empty() {
        return Err(BAD.into());
    }
    let page = cards(ordered, start + PAGE_SIZE < all.len())?;
    if page.has_next_page && page.books.is_empty() {
        return Err(LIMIT.into());
    }
    Ok(page)
}

fn cursor(raw: &str) -> ResultOf<&str> {
    if raw.is_empty()
        || raw.len() > 512
        || !raw
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.~%".contains(&c))
    {
        return Err(DENIED.into());
    }
    // This cursor is already encoded. Validate escapes without replacing the
    // value sent back, and never allow fresh query parameters.
    let _ = decode_query_value(raw)?;
    Ok(raw)
}

fn search(q: &str, n: u32) -> ResultOf<BookPage> {
    // The ABI carries a page number. Reconstruct the first continuation
    // locally without a persistent cursor, a guessed offset or a third GET.
    if n > 2 {
        return Err(LIMIT.into());
    }
    let base = format!(
        "search/all?searchText={}&isIncludeAdult=false&size={PAGE_SIZE}&isCheckDevice=true&contentsThumbnailType=MAIN&sort=POPULAR",
        encode(q)
    );
    let mut data = api(&format!("{base}&page=0"), None)?;
    let mut visible = 0;
    for window in 0..2 {
        let rows = array(&data["contents"])?;
        if rows.len() > PAGE_SIZE {
            return Err(LIMIT.into());
        }
        let page = cards(rows, data["hasNext"].as_bool().ok_or(BAD)?)?;
        // The service searches novels and comics together. An all-novel
        // window consumes one request, not a visible result page.
        if !page.books.is_empty() {
            visible += 1;
            if visible == n {
                return Ok(page);
            }
        }
        if !page.has_next_page {
            return cards([], false);
        }
        if window == 0 {
            let next = cursor(required(&data["nextPagination"])?)?;
            data = api(&format!("{base}&page=1&nextPagination={next}"), None)?;
        }
    }
    Err(LIMIT.into())
}

fn direct(q: &str) -> ResultOf<BookPage> {
    let root = SITE.strip_prefix("https://www.").ok_or(DENIED)?;
    let raw = q.strip_prefix("https://").ok_or(DENIED)?;
    let (host, rest) = raw.split_once('/').ok_or(DENIED)?;
    if host.strip_prefix("www.").unwrap_or(host) != root {
        return Err(DENIED.into());
    }
    let path = rest
        .split(['?', '#'])
        .next()
        .ok_or(DENIED)?
        .trim_end_matches('/');
    let key = if let Some(tail) = path.strip_prefix("viewer/") {
        let (work, episode) = tail.split_once('/').ok_or(DENIED)?;
        alias(episode)?;
        alias(work)?
    } else {
        series(path)?
    };
    Ok(one_book(details(&format!("detail/{key}"))?))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if mode == "search" && !q.is_empty() {
        if q.contains("://") {
            return if n == 1 { direct(q) } else { Err(LIMIT.into()) };
        }
        return search(q, n);
    }
    let sort = match SORTS
        .iter()
        .position(|label| *label == filter_text(filters, "sort"))
    {
        Some(2) => "LATEST_BOM",
        Some(1) => "LATEST",
        _ if mode == "latest" => "LATEST",
        _ => "POPULAR",
    };
    tab(sort, n)
}

fn content(path: &str) -> ResultOf<Value> {
    let key = series(path)?;
    let row = api(&format!("contents/{key}?isNotLoginAdult=false"), None)?;
    if row["alias"] != key {
        return Err(BAD.into());
    }
    if row["type"] != "COMIC" || row["isAdult"] != false || row["isEpub"] != false {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = content(path)?;
    let authors = array(&data["creators"])?
        .iter()
        .filter(|p| p["type"] != "ARTIST")
        .map(|p| required(&p["name"]))
        .collect::<ResultOf<Vec<_>>>()?;
    let mut genres = vec![];
    for tag in array(&data["tags"])? {
        let kind = required(&tag["type"])?;
        if kind != "FREETIME" && !kind.contains("SCHEDULE") {
            let label = required(&tag["name"])?.to_owned();
            if !genres.contains(&label) {
                if genres.len() == 128 {
                    return Err(LIMIT.into());
                }
                genres.push(label);
            }
        }
    }
    let status = match data["status"].as_str() {
        Some("SCHEDULED") => Some("Ongoing".into()),
        Some("COMPLETED") => Some("Completed".into()),
        Some("PAUSED") => Some("On hiatus".into()),
        _ => None,
    };
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&data["title"])?.to_owned(),
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        cover_url: cover(thumbnail(&data)),
        description: required(&data["synopsis"]).ok().map(String::from),
        status,
        genres,
    })
}

// Both the ordinary price and any event price must be free. A purchase,
// login or age decision is never inferred from a successful viewer response.
fn open(row: &Value) -> bool {
    row["isLogin"] == false
        && row["isAdult"] == false
        && row["possessionCoin"].as_u64() == Some(0)
        && free_event(row)
}

fn free_event(row: &Value) -> bool {
    (row["eventPossessionCoin"].is_null() || row["eventPossessionCoin"].as_u64() == Some(0))
        && (row["purchaseStatus"].is_null() || row["purchaseStatus"] == "NONE")
}

fn number(label: &str, series_title: &str) -> Option<f32> {
    let raw = label
        .strip_prefix(series_title)
        .unwrap_or(label)
        .trim_start();
    let raw = raw.strip_prefix(['(', '（', '【']).unwrap_or(raw);
    let raw = ["CAP", "Ép.", "ตอนที่", "제", "第", "Vol."]
        .into_iter()
        .find_map(|prefix| raw.strip_prefix(prefix))
        .unwrap_or(raw)
        .trim_start();
    let digits = raw.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let mut end = digits;
    if let Some(fraction) = raw[digits..].strip_prefix('.') {
        let size = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if size != 0 {
            end += 1 + size;
        }
    }
    let tail = raw[end..].trim_start();
    if !tail.is_empty()
        && !tail.starts_with(['화', '話', '巻', '<', '(', '（', ')', '）', '【', ':'])
        && !tail
            .strip_prefix('-')
            .is_some_and(|s| s.trim_start().starts_with(|c: char| !c.is_numeric()))
    {
        return None;
    }
    raw[..end].parse().ok()
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    if n != 1 {
        return Err(LIMIT.into());
    }
    let data = content(path)?;
    let title = required(&data["title"])?;
    let episodes = array(&data["episodes"])?;
    let mut chapters = vec![];
    let mut seen = BTreeSet::new();
    for ep in episodes.iter().rev() {
        let id = alias(ep["alias"].as_str().ok_or(BAD)?)?;
        // A paid row and a free row with the same identity are ambiguous.
        if !seen.insert(id) {
            return Err(BAD.into());
        }
        if !open(ep) {
            continue;
        }
        let label = required(&ep["title"])?;
        let name = match required(&ep["subTitle"]) {
            Ok(sub) => format!("{label} - {sub}"),
            Err(_) => label.to_owned(),
        };
        let mut row = chapter(path, id, &name, number(label, title))?;
        row.date_upload = ep["openedAt"].as_i64().filter(|t| *t > 0);
        chapters.push(row);
    }
    if chapters.is_empty() {
        return Err(if episodes.is_empty() { BAD } else { DENIED }.into());
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication: Publication::titled(title),
    })
}

pub fn images(selected: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let work = series(selected)?;
    let episode = alias(id)?;
    let data = api(
        &format!("contents/viewer/{work}/{episode}?isNotLoginAdult=false"),
        None,
    )?;
    // Never treat a new restriction in the viewer as a successful read,
    // even if the public index had listed this episode a moment earlier.
    if data["isScramble"] != false
        || data["isEncryptedImage"] != false
        || data.get("isLogin").is_some_and(|v| v != false)
        || data.get("isAdult").is_some_and(|v| v != false)
        || data
            .get("possessionCoin")
            .is_some_and(|v| v.as_u64() != Some(0))
        || !free_event(&data)
    {
        return Err(DENIED.into());
    }
    let files = array(&data["images"])?;
    if files.is_empty() {
        return Err(BAD.into());
    }
    if files.len() > 1024 {
        return Err(LIMIT.into());
    }
    let pages = files
        .iter()
        .map(|file| image(SITE, required(&file["imagePath"])?))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(Images::Direct(pages))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn episode_ordinal_is_independent_of_season_and_series_numbers() {
        for (label, expected) in [
            ("Paper 3 第1話", Some(1.)),
            ("Paper 3 제 4.5화", Some(4.5)),
            ("ตอนที่ 2", Some(2.)),
            ("CAP 13", Some(13.)),
            ("Ép. 8", Some(8.)),
            ("7 - 8", None),
            ("Season 3", None),
        ] {
            assert_eq!(number(label, "Paper 3"), expected);
        }
    }

    #[test]
    fn never_infer_public_access_from_an_event_or_purchase() {
        let base = serde_json::json!({"isAdult":false,"isLogin":false,"possessionCoin":0});
        assert!(open(&base));
        for (field, value) in [
            ("isLogin", Value::Null),
            ("isAdult", Value::Bool(true)),
            ("possessionCoin", Value::from(1)),
            ("eventPossessionCoin", Value::from(1)),
            ("purchaseStatus", Value::from("PAID")),
        ] {
            let mut row = base.clone();
            row[field] = value;
            assert!(!open(&row));
        }
    }
}
