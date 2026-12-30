// Adapted from IReader-extensions (758284b5800d)
// sources/en/lnmtl/main/src/ireader/lnmtl/LnMtl.kt
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct LnMtl;

fn search(q: &str, page: u32) -> R<BookPage> {
    let home = LnMtl::get("/")?.body;
    let path = home
        .split_once("prefetch: '/")
        .and_then(|(_, rest)| rest.split_once('\''))
        .map(|(path, _)| path)
        .filter(|path| path.ends_with(".json") && path.split('/').all(|s| segment(s).is_ok()))
        .ok_or(INVALID)?;
    let data = LnMtl::json(&LnMtl::key(&format!("/{path}"))?)?;
    let needle = q.to_lowercase();
    let mut books = Vec::new();
    for entry in array(&data)? {
        let title = string(entry, "name");
        if !title.to_lowercase().contains(&needle) {
            continue;
        }
        let slug = segment(string(entry, "slug"))?;
        books.push(BookItem {
            key: LnMtl::key(&format!("/novel/{slug}"))?,
            title: title.to_owned(),
            author: None,
            cover_url: LnMtl::cover(string(entry, "image")),
        });
    }
    let (range, more) = page_window(books.len(), page, 100)?;
    Ok(book_page(books.drain(range).collect(), more))
}

// LNMTLResponse.current_page is nullable. Only a one-page volume is unambiguous.
fn volume_page(data: &Value) -> Option<u64> {
    if data["current_page"].is_null() && data["last_page"].as_u64() == Some(1) {
        Some(1)
    } else {
        data["current_page"].as_u64()
    }
}

// The page embeds two JSON values. Read only those values, never run the script.
fn volume(html: &str, page: u32) -> R<ChapterPage> {
    let (_, payload) = html.split_once("lnmtl.firstResponse").ok_or(INVALID)?;
    let (first, rest) = json_prefix(payload.trim_start().strip_prefix('=').ok_or(INVALID)?)?;
    let rest = rest.trim_start().strip_prefix(';').ok_or(INVALID)?;
    let rest = rest
        .trim_start()
        .strip_prefix("lnmtl.volumes")
        .ok_or(INVALID)?;
    let (volumes, rest) = json_prefix(rest.trim_start().strip_prefix('=').ok_or(INVALID)?)?;
    if !rest.trim_start().starts_with(';') {
        return Err(INVALID.into());
    }
    let volumes = array(&volumes)?;
    if volumes.len() > 100 {
        return Err(LIMIT.into());
    }
    let mut ids = BTreeSet::new();
    let mut novel = first["data"][0]["novel_id"].as_u64();
    for item in volumes {
        if !ids.insert(item["id"].as_u64().ok_or(INVALID)?) {
            return Err(INVALID.into());
        }
        if let Some(owner) = item["novel_id"].as_u64()
            && *novel.get_or_insert(owner) != owner
        {
            return Err(INVALID.into());
        }
    }
    let position = page as usize - 1;
    let id = if volumes.is_empty() && page == 1 {
        first["data"][0]["volume_id"].as_u64()
    } else {
        volumes.get(position).and_then(|v| v["id"].as_u64())
    }
    .ok_or(INVALID)?;
    let has_first =
        volume_page(&first) == Some(1) && first["data"][0]["volume_id"].as_u64() == Some(id);
    let mut rows = Vec::new();
    let mut current = 1;
    let mut last_page = None;
    let mut total = None;
    let mut received = 0_u64;
    loop {
        let downloaded;
        let data = if current == 1 && has_first {
            &first
        } else {
            downloaded = LnMtl::json(&format!("/chapter?page={current}&volumeId={id}"))?;
            &downloaded
        };
        let last = data["last_page"].as_u64().ok_or(INVALID)?;
        if last > 8 {
            return Err(LIMIT.into());
        }
        if current > last
            || *last_page.get_or_insert(last) != last
            || volume_page(data) != Some(current)
        {
            return Err(INVALID.into());
        }
        // LNMTLResponse counts all rows, including those not available to read.
        let entries = array(&data["data"])?;
        if entries.is_empty()
            || data["from"]
                .as_u64()
                .is_some_and(|start| start != received + 1)
        {
            return Err(INVALID.into());
        }
        received += entries.len() as u64;
        if received > 10_000 {
            return Err(LIMIT.into());
        }
        if let Some(count) = data["total"].as_u64()
            && *total.get_or_insert(count) != count
        {
            return Err(INVALID.into());
        }
        if data["to"].as_u64().is_some_and(|end| end != received)
            || total
                .is_some_and(|count| received > count || (current == last) != (received == count))
        {
            return Err(INVALID.into());
        }
        for entry in entries {
            if entry["volume_id"].as_u64() != Some(id)
                || entry["novel_id"]
                    .as_u64()
                    .is_some_and(|owner| *novel.get_or_insert(owner) != owner)
            {
                return Err(INVALID.into());
            }
            if public_chapter(entry).is_err() {
                continue;
            }
            rows.push(ChapterItem {
                key: LnMtl::key(string(entry, "url"))?,
                title: required(string(entry, "title"))?,
                number: number(&scalar(&entry["number"])),
                date_upload: None,
            });
        }
        if current == last {
            break;
        }
        current += 1;
    }
    let has_next_page = position + 1 < volumes.len();
    if rows.is_empty() {
        if page == 1 && !has_next_page {
            return Err(LOCKED.into());
        }
        return Ok(ChapterPage {
            chapters: rows,
            has_next_page,
        });
    }
    ordered(&mut rows);
    chapter_page(rows, has_next_page)
}

impl Profile for LnMtl {
    const ID: &'static str = "org.omnira.en.lnmtl";
    const VERSION: u32 = 4;
    const NAME: &'static str = "LnMtl";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://lnmtl.com";
    const DESCRIPTION: &'static str =
        "Browse English machine translations by date, name or favourites and read public volumes.";
    const FEEDS: &'static [(&'static str, &'static str)] = &[
        ("favourites", "Favourites"),
        ("latest", "Date"),
        ("name", "Name"),
    ];
    const PAGES: &'static [Action] = DETAILS;

    fn filters() -> Vec<FilterDef> {
        vec![
            select("order", "Order", &["Descending", "Ascending"]),
            select("status", "Status", &["All", "Ongoing", "Finished"]),
        ]
    }

    fn catalog(feed: &str, page: u32, query: Option<&str>, fields: &[FilterValue]) -> R<BookPage> {
        if let Some(q) = query {
            return search(q, page);
        }
        let by = if feed == "latest" { "date" } else { feed };
        let order = match choice(fields, "order") {
            Some("Ascending") => "asc",
            None if feed == "name" => "asc",
            _ => "desc",
        };
        let filter = choice(fields, "status")
            .unwrap_or("All")
            .to_ascii_lowercase();
        let html = Self::get(&format!(
            "/novel?orderBy={by}&order={order}&filter={filter}&page={page}"
        ))?
        .body;
        let books = cards::<Self>(&html, ".media", ".media-title a", ".media-title a", "img")?;
        let more = Node::parse(&html)?
            .select_first(".pagination li:last-child:not(.disabled)")?
            .is_some();
        Ok(catalog_page(books, page < 100 && more))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        details::<Self>(
            key,
            html,
            Info {
                title: "span.novel-name",
                summary: ".description p",
                cover: ".media-left img",
                ..Info::default()
            },
        )
    }

    fn chapters(key: &str, page: u32) -> R<ChapterPage> {
        let response = Self::get(key)?;
        if response.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
            return Err(INVALID.into());
        }
        volume(&response.body, page)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        let response = Self::get(key)?;
        if response.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
            return Err(INVALID.into());
        }
        let doc = reader_document(&response.body)?;
        let lines = values(
            &doc,
            &reader_selector(".translated:not([hidden]):not([hidden] *)"),
        )?;
        let pages = lines.into_iter().map(|text| Part::Text { text }).collect();
        with_title(pages, text(&doc, &reader_selector(".chapter-title"))?)
    }
}

export_extended_source!(Source<LnMtl>, ireader_ids = [82, 5475081638229100683]);
