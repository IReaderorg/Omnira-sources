// SPDX-License-Identifier: Apache-2.0
// Keiyoushi Manga18.kt and Filters.kt. All registrations are mature.
use super::*;
include!("../mihon_mangathemesia/calendar.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");
use base64::Engine;

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> {
    Some(from_link)
}

pub fn filters() -> Vec<FilterDef> {
    if SLUG == "hanman18" {
        return vec![];
    }
    let mut defs = catalog_fields("tag", "Tag name", 1);
    defs.push(choice("sort", "Tag sort", &["Latest", "Views", "A-Z"]));
    defs
}

fn public_tags(doc: &Node) -> Reply<Catalog> {
    let mut options = vec![];
    for item in doc.select("div.grid_cate li > a")?.into_iter().take(128) {
        if let Some(href) = item.attr("href")
            && let Some(tag) = href.trim_end_matches('/').rsplit('/').next()
            && !tag.contains(['?', '#'])
        {
            options.push((item.text().trim().into(), tag.into()));
        }
    }
    Ok(options)
}

pub fn browse(listing: &str, query: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let tags = selections(f, "tag");
    let url = match listing {
        "popular" => format!("{BASE}/list-manga/{n}?order_by=views"),
        "latest" => format!("{BASE}/list-manga/{n}"),
        _ if query.is_empty() && !tags.is_empty() && SLUG != "hanman18" => {
            let options = public_tags(&document(&format!("{BASE}/list-manga/1"))?)?;
            remember(&options);
            let selected = wire_values(&tags, &options)?;
            let tag = selected.first().ok_or(INVALID)?;
            let sort = match field(f, "sort") {
                "Views" => "?order_by=views",
                "A-Z" => "?order_by=name",
                _ => "",
            };
            format!("{BASE}/manga-list/{}/{n}{sort}", encode(tag))
        }
        _ => format!("{BASE}/list-manga/{n}?search={}", encode(query)),
    };
    let doc = document(&url)?;
    if n == 1
        && SLUG != "hanman18"
        && let Ok(options) = public_tags(&doc)
    {
        remember(&options);
    }
    let mut books = vec![];
    for node in doc.select("div.story_item")? {
        let href = first(&node, "a")?.attr("href").ok_or(INVALID)?;
        books.push(BookItem {
            key: link(&url, &href)?,
            title: first(&node, "div.mg_info > div.mg_name a")?.text(),
            author: None,
            cover_url: cover(&url, node.select_first("img")?.and_then(|n| n.attr("src"))),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first(".pagination > li:last-child:not(.active)")?
            .is_some(),
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let doc = document(key)?;
    let info = first(&doc, "div.detail_listInfo")?;
    let mut credits = Vec::new();
    let mut alternate = None;
    let mut status = None;
    for node in info.select("div.item")? {
        let name = label(&node, "div.info_label")?
            .unwrap_or_default()
            .to_lowercase();
        let value = label(&node, "div.info_value")?.filter(|v| v != "Updating");
        if name.contains("author") || name.contains("autor") || name.contains("artist") {
            if let Some(name) = value.filter(|v| !credits.contains(v)) {
                credits.push(name);
            }
        } else if name.contains("other name") {
            alternate = value;
        } else if name.contains("status") {
            status = match value.as_deref() {
                Some("On Going") => Some("Ongoing".into()),
                Some("Completed") => Some("Completed".into()),
                _ => None,
            };
        }
    }
    let title = first(&doc, "div.detail_name > h1")?.text();
    let mut text = labels(&doc, "div.detail_reviewContent")?;
    text.extend(alternate.filter(|name| name != &title));
    let author = (!credits.is_empty()).then(|| credits.join(", "));
    Ok(BookDetails {
        key: key.into(),
        title,
        author,
        status,
        genres: labels(&info, "div.info_value > a[href*='/manga-list/']")?,
        description: (!text.is_empty()).then(|| text.join("\n\n")),
        cover_url: cover(
            key,
            doc.select_first("div.detail_avatar > img")?
                .and_then(|n| n.attr("src")),
        ),
    })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let doc = document(key)?;
    let mut alternate = None;
    for field in doc.select("div.detail_listInfo div.item")? {
        if label(&field, "div.info_label")?.is_some_and(|s| s.to_lowercase().contains("other name"))
        {
            alternate = label(&field, "div.info_value")?.filter(|v| v != "Updating");
            break;
        }
    }
    let names = series_names(label(&doc, "div.detail_name > h1")?, alternate);
    doc.select("div.chapter_box .item")?
        .iter()
        .rev()
        .map(|node| {
            let a = first(node, "a")?;
            let mut c = chapter(link(key, &a.attr("href").ok_or(INVALID)?)?, a.text())?;
            c.series = names.clone();
            c.date_upload = label(node, "p")?.and_then(|s| upload_date(&s, None, true));
            Ok(c)
        })
        .collect()
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let body = get(key)?;
    let doc = Node::parse(&body)?;
    let script = doc
        .select("script")?
        .into_iter()
        .map(|v| v.outer_html())
        .find(|v| v.contains("slides_p_path"))
        .ok_or(INVALID)?;
    let data = script
        .split_once("slides_p_path")
        .and_then(|(_, s)| s.split_once('['))
        .and_then(|(_, s)| s.split_once(']'))
        .ok_or(INVALID)?
        .0;
    let data = data.trim().trim_end_matches(',');
    if data.split(',').count() > 512 {
        return Err(LIMIT.into());
    }
    data.split(',')
        .map(|s| {
            if s.len() > 8192 {
                return Err(LIMIT.into());
            }
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(s.trim().trim_matches('"'))
                .map_err(|_| INVALID)?;
            absolute(key, std::str::from_utf8(&bytes).map_err(|_| INVALID)?)
        })
        .collect()
}

fn from_link(url: &str) -> Reply<BookDetails> {
    if !path(url)?.starts_with("manhwa/") {
        return Err(DENIED.into());
    }
    details(url)
}

include!("../mihon_mangathemesia/catalog_filters.rs");
