// SPDX-License-Identifier: Apache-2.0
// Keiyoushi Mangaverse.kt. Language is part of each public series path.
use super::*;
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/images.rs");
include!("../mihon_mangathemesia/controls.rs");
use serde_json::Value;

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> {
    Some(from_link)
}

pub fn filters() -> Vec<FilterDef> {
    vec![choice("lang", "Language", LANGUAGES)]
}

fn original(image: String) -> String {
    if let Some((stem, ext)) = image.rsplit_once('.')
        && let Some((prefix, size)) = stem.rsplit_once('-')
        && let Some((width, height)) = size.split_once('x')
        && width.parse::<u32>().is_ok()
        && height.parse::<u32>().is_ok()
        && ext.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return format!("{prefix}.{ext}");
    }
    image
}

fn language(value: &str) -> String {
    if SLUG == "mangamulti" {
        value.split('-').next().unwrap_or("").to_owned()
    } else {
        value.to_lowercase()
    }
}

fn check(key: &str, series: bool) -> Reply<&str> {
    let parts: Vec<_> = path(key)?.split('/').collect();
    if parts.len() != 3
        || (parts[1] == "manga") != series
        || !parts[2].ends_with(".html")
        || !LANGUAGES.iter().any(|s| language(s) == parts[0])
    {
        return Err(DENIED.into());
    }
    Ok(parts[0])
}

// Public WordPress pagination state stays local to this one operation.
fn more(doc: &Node, lang: &str, page: u32, category: Option<&str>) -> Reply<(Node, bool)> {
    let script = first(doc, "script#mangaverse-load-more-js-extra")?.outer_html();
    let data = script
        .split_once('>')
        .and_then(|(_, s)| s.split_once('='))
        .ok_or(INVALID)?
        .1;
    let config = serde_json::Deserializer::from_str(data)
        .into_iter::<Value>()
        .next()
        .ok_or(INVALID)?
        .map_err(|_| INVALID)?;
    let nonce = config["nonce"]
        .as_str()
        .filter(|v| v.len() <= 128)
        .ok_or(INVALID)?;
    let kind = if category.is_some() {
        "series"
    } else {
        "series_grid"
    };
    let mut body = format!(
        "action=mangaverse_load_more&nonce={}&lang={lang}&type={kind}&page={page}",
        encode(nonce)
    );
    if let Some(id) = category {
        body.push_str(&format!("&category_id={}&order=desc", encode(id)));
    }
    let mut request = HostHttpRequest::post(format!("{BASE}/wp-admin/admin-ajax.php"), body);
    request.headers.insert(
        "content-type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    let data: Value =
        serde_json::from_str(&response(http::request(&request)?)?).map_err(|_| INVALID)?;
    if data["success"].as_bool() == Some(false) {
        return Err(DENIED.into());
    }
    let data = &data["data"];
    Ok((
        Node::parse(data["html"].as_str().ok_or(INVALID)?)?,
        data["has_more"].as_bool().ok_or(INVALID)?,
    ))
}

pub fn browse(_: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let selected = field(f, "lang");
    let lang = language(if selected.is_empty() {
        LANGUAGES[0]
    } else if LANGUAGES.contains(&selected) {
        selected
    } else {
        return Err(DENIED.into());
    });
    if !q.is_empty() && n != 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let home = format!("{BASE}/{lang}/");
    let (doc, has_next_page, selector) = if !q.is_empty() {
        (
            document(&format!("{home}?s={}&lang={lang}", encode(q)))?,
            false,
            ".search-series-results .series-card a.series-card-link",
        )
    } else {
        let doc = document(&home)?;
        let next = doc.select_first("#load-more-series-grid")?.is_some();
        let (doc, next) = if n == 1 {
            (doc, next)
        } else if next {
            more(&doc, &lang, n, None)?
        } else {
            return Err(UNSUPPORTED.into());
        };
        (doc, next, ".series-card a.series-card-link")
    };
    let mut books = vec![];
    for a in doc.select(selector)? {
        let key = link(&home, &a.attr("href").ok_or(INVALID)?)?;
        if check(&key, true)? != lang {
            continue;
        }
        let image = a
            .select_first(".series-card-thumb")?
            .and_then(|node| node.attr("style"))
            .and_then(|s| Some(s.split_once("url('")?.1.split_once("')")?.0.to_string()));
        books.push(BookItem {
            key,
            title: first(&a, ".series-card-title")?.text(),
            author: None,
            cover_url: cover(&home, image.map(original)),
        });
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    check(key, true)?;
    let doc = document(key)?;
    Ok(BookDetails {
        key: key.into(),
        title: first(&doc, "h1.series-title")?.text(),
        description: label(&doc, ".series-description")?,
        author: None,
        status: None,
        genres: vec![],
        cover_url: cover(
            key,
            doc.select_first(".series-header-thumbnail img")?
                .and_then(|n| n.attr("src"))
                .map(original),
        ),
    })
}

fn entries(doc: &Node, key: &str, lang: &str) -> Reply<Vec<ChapterRow>> {
    doc.select("article.chapter-item a.chapter-link")?
        .iter()
        .map(|a| {
            let url = link(key, &a.attr("href").ok_or(INVALID)?)?;
            if check(&url, false)? != lang {
                return Err(DENIED.into());
            }
            let parent = path(key)?
                .strip_suffix(".html")
                .and_then(|p| p.rsplit('/').next())
                .ok_or(INVALID)?;
            if path(&url)?.split('/').nth(1) != Some(parent) {
                return Err(DENIED.into());
            }
            let mut row = chapter(url, first(a, ".chapter-title")?.text())?;
            row.language = LANGUAGES
                .iter()
                .find(|name| language(name) == lang)
                .map(|name| name.to_string());
            let suffix = row.title.rsplit(", ").next().unwrap_or("");
            let num: String = suffix
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            row.number = num.parse::<f32>().ok().filter(|v| v.is_finite());
            Ok(row)
        })
        .collect()
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let lang = check(key, true)?;
    let doc = document(key)?;
    let mut rows = entries(&doc, key, lang)?;
    if let Some(button) = doc.select_first("#load-more-series")? {
        let id = button.attr("data-category").ok_or(INVALID)?;
        if id.is_empty() || id.len() > 48 {
            return Err(INVALID.into());
        }
        let mut seen: std::collections::BTreeSet<_> = rows.iter().map(|v| v.key.clone()).collect();
        for page in 2..=8 {
            let (fragment, next) = more(&doc, lang, page, Some(&id))?;
            let mut batch = entries(&fragment, key, lang)?;
            batch.retain(|v| seen.insert(v.key.clone()));
            if seen.len() > 1600 {
                return Err(LIMIT.into());
            }
            if batch.is_empty() && next {
                return Err(INVALID.into());
            }
            rows.extend(batch);
            if !next {
                break;
            }
            if page == 8 {
                return Err(LIMIT.into());
            }
        }
    }
    let names = series_names(label(&doc, "h1.series-title")?, None);
    for row in &mut rows {
        row.series = names.clone();
    }
    rows.reverse();
    Ok(rows)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    check(key, false)?;
    images(
        &document(key)?,
        key,
        ".entry-content figure > img",
        &["data-src"],
    )
}

fn from_link(url: &str) -> Reply<BookDetails> {
    let pieces: Vec<_> = path(url)?.trim_end_matches('/').split('/').collect();
    let [language, series, file] = pieces.as_slice() else {
        return Err(DENIED.into());
    };
    if *series != "manga" {
        let mut matches = chapters(&format!("{BASE}/{language}/manga/{series}.html"))?.into_iter();
        if !matches.any(|v| v.key.trim_end_matches('/') == url.trim_end_matches('/')) {
            return Err(DENIED.into());
        }
    }
    let name = if *series == "manga" {
        file.to_string()
    } else {
        format!("{series}.html")
    };
    details(&format!("{BASE}/{language}/manga/{name}"))
}
