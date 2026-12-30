// Adapted from IReader-extensions (758284b5800d)
// sources/en/wtrlab/main/src/ireader/wtrlab/WtrLab.kt
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct WtrLab;

fn props(doc: &Node) -> R<Value> {
    let script = doc.select_first("script#__NEXT_DATA__")?.ok_or(INVALID)?;
    parse(&script.text())?
        .pointer_mut("/props/pageProps")
        .filter(|v| v.is_object())
        .map(Value::take)
        .ok_or_else(|| INVALID.into())
}

fn raw_id(key: &str) -> R<&str> {
    let (id, slug) = path(key, WtrLab::BASE, "/en/novel/")?
        .split_once('/')
        .ok_or(INVALID)?;
    segment(slug)?;
    if !digits(id) {
        return Err(INVALID.into());
    }
    Ok(id)
}

fn book(row: &Value) -> R<BookItem> {
    let id = scalar(&row["raw_id"]);
    if !digits(&id) {
        return Err(INVALID.into());
    }
    let slug = segment(string(row, "slug"))?;
    let data = &row["data"];
    Ok(BookItem {
        key: WtrLab::key(&format!("/en/novel/{id}/{slug}"))?,
        title: required(string(data, "title"))?,
        author: optional(string(data, "author")).or_else(|| optional(string(row, "author"))),
        cover_url: WtrLab::cover(string(data, "image")),
    })
}

// WtrLab.kt selects by the order in the URL. The body's data-chapter-id
// is a separate identifier, and neighbouring chapters can be preloaded.
fn web_chapter(doc: &Node, url: &str, order: &str) -> R<Vec<Part>> {
    let sections = doc.select(&reader_selector(&format!("#chapter-{order}")))?;
    let section = match sections.as_slice() {
        [] => return Err(OFFLINE.into()),
        [section] => section,
        _ => return Err(INVALID.into()),
    };
    if section.attr("data-locked").is_some_and(|v| v != "false")
        || section
            .select_first(concat!(
                ".paywall, .chapter-paywall, .chapter-locked, .locked-chapter, ",
                "[data-preview], [data-locked]:not([data-locked=false])"
            ))?
            .is_some()
    {
        return Err(LOCKED.into());
    }
    let bodies = section.select(&reader_selector(".chapter-body[data-chapter-id]"))?;
    let mut ids = bodies
        .iter()
        .filter_map(|body| body.attr("data-chapter-id"));
    let id = ids.next().filter(|s| !s.trim().is_empty()).ok_or(OFFLINE)?;
    if ids.any(|other| other != id) {
        return Err(INVALID.into());
    }
    selected::<WtrLab>(
        url,
        section,
        &reader_selector(".chapter-body[data-chapter-id] .wtr-line[data-line]"),
        "script, style, noscript, [aria-busy=true], img",
    )
}

impl Profile for WtrLab {
    const ID: &'static str = "org.omnira.en.wtrlab";
    const VERSION: u32 = 4;
    const NAME: &'static str = "WTRLab";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://wtr-lab.com";
    const DESCRIPTION: &'static str =
        "English novel listings and unlocked web translation chapters from WTRLab.";
    const FEEDS: &'static [(&'static str, &'static str)] = &[("latest", "Latest")];
    const ROWS: bool = false;
    const PAGES: &'static [Action] = DETAILS;

    fn catalog(_: &str, page: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        let (result, field) = if let Some(q) = query {
            if page != 1 {
                return Ok(book_page(Vec::new(), false));
            }
            let body = serde_json::json!({"text": q}).to_string();
            let mut req = HostHttpRequest::post(format!("{}/api/search", Self::BASE), body);
            req.headers
                .insert("content-type".into(), "application/json".into());
            (parse(&Self::request(req)?.body)?, "data")
        } else {
            let html = Self::get(&format!("/en/novel-list?page={page}"))?.body;
            (props(&Node::parse(&html)?)?, "series")
        };
        let entries = array(&result[field])?
            .iter()
            .filter_map(|v| book(v).ok())
            .collect();
        let count = scalar(&result["count"]).parse::<u32>().unwrap_or_default();
        Ok(catalog_page(
            entries,
            query.is_none() && page < 100 && page * 10 < count,
        ))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        let doc = Node::parse(html)?;
        let props = props(&doc)?;
        let row = &props["serie"]["serie_data"];
        let item = book(row)?;
        if raw_id(key)? != raw_id(&item.key)? {
            return Err(INVALID.into());
        }
        let mut genres = values(&doc, "a[href*='/novel-list?genre=']")?;
        let mut seen = BTreeSet::new();
        genres.retain(|g| seen.insert(g.clone()));
        Ok(BookDetails {
            key: key.into(),
            title: item.title,
            author: item.author,
            description: optional(string(&row["data"], "description")),
            cover_url: item.cover_url,
            status: match scalar(&row["status"]).as_str() {
                "0" => Some("Ongoing".into()),
                "1" => Some("Completed".into()),
                _ => None,
            },
            genres,
        })
    }

    fn chapters(key: &str, page: u32) -> R<ChapterPage> {
        if page != 1 {
            return Err(INVALID.into());
        }
        let key = key.trim_end_matches('/');
        let data = Self::json(&format!("/api/chapters/{}", raw_id(key)?))?;
        let rows = array(&data["chapters"])?;
        let mut chapters = Vec::new();
        for row in rows {
            if row["locked"] != false || public_chapter(row).is_err() {
                continue;
            }
            let Ok(n) = scalar(&row["order"]).parse::<u32>() else {
                continue;
            };
            chapters.push(ChapterItem {
                key: format!("{key}/chapter-{n}?service=web"),
                title: optional(string(row, "title")).unwrap_or_else(|| format!("Chapter {n}")),
                number: Some(n as f32),
                date_upload: None,
            });
        }
        if chapters.is_empty() && !rows.is_empty() && rows.iter().all(|r| r["locked"] == true) {
            return Err(LOCKED.into());
        }
        ordered(&mut chapters);
        chapter_page(chapters, false)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        let path = key.strip_suffix("?service=web").unwrap_or(key);
        let (book, order) = path.rsplit_once("/chapter-").ok_or(INVALID)?;
        raw_id(book)?;
        if !digits(order) {
            return Err(INVALID.into());
        }
        let url = format!("{path}?service=web");
        let response = Self::get(&url)?;
        if response.final_url != url {
            return Err(INVALID.into());
        }
        web_chapter(&Node::parse(&response.body)?, &url, order)
    }
}

export_extended_source!(Source<WtrLab>, ireader_ids = [7279785898999559336]);
