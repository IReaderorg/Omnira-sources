// Adapted from IReader-extensions (758284b5800d)
// sources/en/novelshub/main/src/ireader/novelshub/Novelshub.kt
// sources/en/noveldex/main/src/ireader/noveldex/shared/NovelDexReader.kt
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_source_sdk::export_extended_source;
use omnira_template_novel_pages::*;
use omnira_template_simple_html::factory::Factory;
use std::collections::BTreeSet;

const BASE: &str = "https://noveldex.io";
const SORTS: &[&str] = &["Popular", "Latest", "Updated", "Trending"];
const STATES: &[&str] = &[
    "Any",
    "Ongoing",
    "Completed",
    "Hiatus",
    "Dropped",
    "Discontinued",
    "Upcoming",
];
const ORIGINS: &[&str] = &["Any", "Korean", "Japanese", "Chinese", "Other"];
const ADULT: &[&str] = &["Exclude", "Include", "Only"];

#[derive(Default)]
pub struct Novelshub;

// Historical URLs identify existing books. Only BASE is a request destination.
fn series(key: &str) -> Result<&str, String> {
    let path = [
        BASE,
        "https://novelshub.org",
        "https://www.novelshub.org",
        "",
    ]
    .iter()
    .find_map(|root| key.strip_prefix(*root)?.strip_prefix("/series/novel/"))
    .ok_or(DENIED)?;
    slug(path.trim_end_matches('/'))
}

fn position(raw: &str) -> Result<&str, String> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if raw.len() > 16
        || !raw
            .split_once('.')
            .map_or_else(|| digits(raw), |(a, b)| digits(a) && digits(b))
    {
        return Err(INVALID.into());
    }
    Ok(if raw.contains('.') {
        raw.trim_end_matches('0').trim_end_matches('.')
    } else {
        raw
    })
}

fn chapter_key(key: &str) -> Result<(&str, &str), String> {
    let (book, n) = key
        .trim_end_matches('/')
        .split_once("/chapter/")
        .ok_or(INVALID)?;
    Ok((series(book)?, position(n)?))
}

fn has_more(result: &Value) -> Result<bool, String> {
    match result["pagination"].get("has_more") {
        None => Ok(false),
        Some(flag) => json_flag(flag).ok_or_else(|| INVALID.into()),
    }
}

fn passes_adult_exclusion(row: &Value) -> bool {
    row.get("is_nsfw")
        .is_none_or(|flag| json_flag(flag) == Some(false))
}

fn item(row: &Value) -> Result<BookItem, String> {
    if !matches!(string(&row["type"]), "" | "novel") {
        return Err(UNSUPPORTED.into());
    }
    let id = slug(string(&row["slug"]))?;
    Ok(BookItem {
        key: format!("{BASE}/series/novel/{id}"),
        title: clean(string(&row["title"])).ok_or(INVALID)?,
        author: clean(string(&row["author"])),
        cover_url: public_key(BASE, string(&row["cover_image"])).ok(),
    })
}

impl Site for Novelshub {
    fn definition(&self) -> Definition<'_> {
        Definition::custom(SourceManifest {
            id: "org.omnira.en.novelshub".into(),
            name: "Novelshub".into(),
            description: "Novelshub novels and public chapters on NovelDex. Adult content restrictions apply.".into(),
            lang: "en".into(),
            version: 4,
            nsfw: true,
            supports_latest: true,
            base_urls: vec![BASE.into()],
        })
    }

    fn capabilities(&self) -> Vec<Capability> {
        vec![CHAPTER_HTML.required(), DATES.optional()]
    }

    fn listings(&self) -> Vec<Listing> {
        SORTS
            .iter()
            .map(|label| Listing {
                id: label.to_ascii_lowercase(),
                label: (*label).into(),
            })
            .collect()
    }

    fn filters(&self) -> Vec<FilterDef> {
        vec![
            select("status", "Status", STATES),
            select("origin", "Origin", ORIGINS),
            select("nsfw", "NSFW", ADULT),
        ]
    }

    fn list(&self, id: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        if !(1..=100).contains(&page) || !SORTS.iter().any(|s| s.to_ascii_lowercase() == id) {
            return Err(INVALID.into());
        }
        let [state, origin, adult] = selections(
            filters,
            [
                ("status", STATES, 0),
                ("origin", ORIGINS, 0),
                ("nsfw", ADULT, 0),
            ],
        )?;
        let mut url = format!(
            "{BASE}/api/ai/series?page={page}&limit=20&sort={id}&nsfw={}&type=novel",
            ADULT[adult].to_ascii_lowercase()
        );
        if state != 0 {
            url.push_str(&format!("&status={}", STATES[state].to_ascii_uppercase()));
        }
        if origin != 0 {
            url.push_str(&format!("&origin={}", ORIGINS[origin].to_ascii_lowercase()));
        }
        let result = data(self, &url)?;
        let mut rows = Vec::new();
        let mut filtered = false;
        for row in array(&result["data"])? {
            if string(&row["type"]) == "comic"
                || (adult == 0 && !passes_adult_exclusion(row))
                || (adult == 2 && json_flag(&row["is_nsfw"]) != Some(true))
            {
                filtered = true;
                continue;
            }
            if let Ok(book) = item(row) {
                rows.push(book);
            }
        }
        let more = page < 100 && has_more(&result)?;
        if more && filtered && rows.is_empty() {
            return Ok(BookPage {
                books: rows,
                has_next_page: true,
            });
        }
        books(rows, more)
    }

    fn search(&self, q: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        let term = q.trim().chars().take(100).collect::<String>();
        if page != 1 || term.chars().count() < 2 || term.chars().any(char::is_control) {
            return Err("factory.query".into());
        }
        let [state, origin, adult] = selections(
            filters,
            [
                ("status", STATES, 0),
                ("origin", ORIGINS, 0),
                ("nsfw", ADULT, 0),
            ],
        )?;
        let url = format!(
            "{BASE}/api/ai/search?q={}&limit=20&nsfw=exclude",
            encode(&term)
        );
        let result = data(self, &url)?;
        let rows = array(&result["results"])?
            .iter()
            .filter(|r| passes_adult_exclusion(r) && adult != 2)
            .filter(|r| state == 0 || string(&r["status"]).eq_ignore_ascii_case(STATES[state]))
            .filter(|r| origin == 0 || string(&r["origin"]).eq_ignore_ascii_case(ORIGINS[origin]))
            .filter_map(|r| item(r).ok())
            .collect();
        books(rows, false)
    }

    fn details(&self, key: &str) -> Result<BookDetails, String> {
        let id = series(key)?;
        let row = data(self, &format!("{BASE}/api/ai/series/{id}?chapters=none"))?;
        let book = item(&row)?;
        if series(&book.key)? != id {
            return Err(INVALID.into());
        }
        let mut genres = Vec::new();
        let mut seen = BTreeSet::new();
        for field in ["genres", "tags"] {
            if let Some(values) = row[field].as_array() {
                for value in values {
                    let label = value
                        .as_str()
                        .or_else(|| value["name"].as_str())
                        .or_else(|| value["title"].as_str())
                        .and_then(clean);
                    if let Some(label) = label
                        && seen.insert(label.to_lowercase())
                    {
                        genres.push(label);
                    }
                }
            }
        }
        Ok(BookDetails {
            key: key.to_owned(),
            title: book.title,
            author: book.author,
            cover_url: book.cover_url,
            description: clean(string(&row["description"])),
            status: status(string(&row["status"])),
            genres,
        })
    }

    fn chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        let id = series(key)?;
        let n = page.unwrap_or(1);
        if !(1..=100).contains(&n) {
            return Err(LIMIT.into());
        }
        let url = format!("{BASE}/api/ai/series/{id}/chapters?page={n}&limit=100&order=asc");
        let index = data(self, &url)?;
        let more = has_more(&index)?;
        let rows = array(&index["chapters"])?;
        if rows.len() > 100 || (more && n == 100) {
            return Err(LIMIT.into());
        }
        if rows.is_empty() && more {
            return Err(INVALID.into());
        }
        let mut seen = BTreeSet::new();
        let mut items = Vec::new();
        let mut times = Vec::new();
        for row in rows.iter().filter(|c| c["is_free"] == true) {
            let raw = match &row["number"] {
                Value::String(s) => s.trim().to_owned(),
                Value::Number(n) => n.to_string(),
                _ => return Err(INVALID.into()),
            };
            let pos = position(&raw)?;
            let url = string(&row["url"]);
            if !url.is_empty() && chapter_key(url)? != (id, pos) {
                return Err(INVALID.into());
            }
            if !seen.insert(pos.to_owned()) {
                continue;
            }
            let title = clean(string(&row["title"])).unwrap_or_else(|| format!("Chapter {pos}"));
            let mut part = chapter(format!("{BASE}/series/novel/{id}/chapter/{pos}"), title);
            part.number = number(&row["number"]);
            items.push(part);
            times.push(string(&row["published_at"]));
        }
        if !times.iter().all(|s| s.is_empty()) && DATES.supported() {
            for (item, date) in items.iter_mut().zip(utilities::dates(&times, None)?) {
                item.date_upload = date;
            }
        }
        Ok(ChapterPage {
            chapters: items,
            has_next_page: more,
        })
    }

    fn content(&self, key: &str) -> Result<Vec<Part>, String> {
        let (id, n) = chapter_key(key)?;
        let url = format!("{BASE}/series/novel/{id}/chapter/{n}");
        let doc = Node::parse(&get(self, &url)?)?;
        reader_gate(&doc)?;
        let links = doc.select("link[rel=canonical]")?;
        let [link] = links.as_slice() else {
            return Err(UNSUPPORTED.into());
        };
        let canonical = link.attr("href").ok_or(INVALID)?;
        if public_key(BASE, &canonical)?.trim_end_matches('/') != url {
            return Err(INVALID.into());
        }
        if doc
            .select_first(concat!(
                "article[data-paywall], article[data-preview], article[data-locked=true], ",
                "article[data-free=false], article.paywall, article[hidden]"
            ))?
            .is_some()
        {
            return Err(PAID.into());
        }
        if doc
            .select_first("article [data-chapter-number] [data-chapter-number]")?
            .is_some()
        {
            return Err(INVALID.into());
        }
        let mut body = None;
        for section in doc.select("article [data-chapter-number]")? {
            let raw = section.attr("data-chapter-number").ok_or(INVALID)?;
            if position(&raw)? != n {
                continue;
            }
            if body.is_some() {
                return Err(INVALID.into());
            }
            // A saved URL can outlive the listing's is_free flag. Do not
            // accept a preview or infer access from the presence of prose.
            match section.attr("data-free").as_deref() {
                Some("true") => {}
                Some("false") => return Err(PAID.into()),
                _ => return Err(INVALID.into()),
            }
            if section.attr("data-locked").is_some_and(|v| v != "false")
                || section.attr("hidden").is_some()
                || section.attr("data-preview").is_some()
                || section.attr("data-paywall").is_some()
                || section
                    .select_first(concat!(
                        "[data-paywall], [data-preview], [data-locked=true], [data-free=false], ",
                        ".paywall, .locked, .chapter-locked, [hidden] [data-reader-prose], ",
                        "[hidden][data-reader-prose]"
                    ))?
                    .is_some()
            {
                return Err(PAID.into());
            }
            let mut fragment = String::new();
            for (index, node) in section
                .select(&reader_selector(&visible_nodes("[data-reader-prose]")))?
                .into_iter()
                .enumerate()
            {
                let part = node.outer_html();
                if index >= 64 || fragment.len() + part.len() > 1024 * 1024 {
                    return Err(LIMIT.into());
                }
                fragment.push_str(&part);
            }
            body = Some(fragment);
        }
        prose(
            &body.ok_or(UNSUPPORTED)?,
            &url,
            BASE,
            "nav, footer, .ads, [aria-busy=true]",
        )
    }
}

export_extended_source!(Factory<Novelshub>, ireader_ids = [7287878848577420054]);
