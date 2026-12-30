// SPDX-License-Identifier: Apache-2.0
//! Keiyoushi Bfang.kt at 79b9d048. Public DOM pages only. No reader grants,
//! comment submission, custom navigation headers, or protected-media fallback.
use crate::{MIRROR, SITE, reader::*};
use omnira_source_sdk::{host::utilities, simple::encode_query_component as encode};
use std::collections::BTreeSet;

const LIST_NEXT: &str =
    "nav[aria-label='Phân trang truyện'] a[aria-label='Trang sau']:not(.is-disabled)";
const CHAPTER_NEXT: &str =
    "nav[aria-label*='Phân trang chương'] a[aria-label='Trang chương sau']:not(.is-disabled)";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")?;
    if path == "manga/" || path.ends_with("//") {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn filters() -> Vec<FilterDef> {
    // Names come from the public catalog form. Only a value in the current
    // form may become a genre ID, never an arbitrary query parameter.
    [("include", "Thể loại"), ("exclude", "Loại trừ thể loại")]
        .into_iter()
        .map(|(id, label)| FilterDef::Text {
            id: id.into(),
            label: label.into(),
        })
        .collect()
}

fn genres(url: &mut String, filters: &[FilterValue]) -> ResultOf<()> {
    if filters.iter().all(|v| v.value.trim().is_empty()) {
        return Ok(());
    }
    let doc = document(&format!("{SITE}/manga"))?;
    let mut options = std::collections::BTreeMap::new();
    for entry in doc.select("form[data-manga-catalog-form] .filter-option[data-genre]")? {
        if let Some(name) = field(&entry, ".filter-name")? {
            let id = entry
                .attr("data-genre")
                .filter(|s| !s.is_empty())
                .ok_or(BAD)?;
            if options
                .insert(name.to_lowercase(), id.clone())
                .is_some_and(|old| old != id)
            {
                return Err(BAD.into());
            }
        }
    }
    let mut seen = BTreeSet::new();
    for kind in ["include", "exclude"] {
        for name in filter_text(filters, kind)
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let id = options.get(&name.to_lowercase()).ok_or(UNSUPPORTED)?;
            if !seen.insert(id) || seen.len() > 16 {
                return Err(UNSUPPORTED.into());
            }
            url.push_str(&format!("&{kind}={}", encode(id)));
        }
    }
    Ok(())
}

fn direct(query: &str) -> ResultOf<BookPage> {
    // A registered alias can identify a series. It does not grant a new host.
    let primary = match MIRROR.and_then(|base| query.strip_prefix(base)?.strip_prefix('/')) {
        Some(path) => format!("{SITE}/{path}"),
        None => query.to_owned(),
    };
    let canonical = primary.split(['?', '#']).next().ok_or(DENIED)?;
    let path = local_path(canonical)?;
    let work = if let Some((parent, _)) = path.split_once("/chapters/") {
        chapter_id(parent, &path)?;
        parent
    } else {
        &path
    };
    validate(work)?;
    Ok(one_book(details(work)?))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if mode == "search" && q.contains("://") {
        if !q.starts_with("https://") {
            return Err(DENIED.into());
        }
        if n != 1 {
            return Err(LIMIT.into());
        }
        return direct(q);
    }
    let mut url = match mode {
        "popular" => format!("{SITE}/manga?sort=views_desc&page={n}"),
        "latest" | "search" => format!("{SITE}/manga?page={n}"),
        _ => return Err(UNSUPPORTED.into()),
    };
    if !q.is_empty() {
        url.push_str(&format!("&q={}", encode(q)));
    }
    genres(&mut url, filters)?;
    let doc = document(&url)?;
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for card in doc.select("article.manga-card--list")? {
        let link = attr(&card, "a[href^='/manga/']", "href")?.ok_or(BAD)?;
        let path = local_path(&link)?;
        validate(&path)?;
        if !seen.insert(path.clone()) {
            continue;
        }
        let title = if let Some(value) = attr(&card, "h3", "title")? {
            value
        } else {
            let mut text = field(&card, "h3")?.ok_or(BAD)?;
            if text.ends_with("...")
                && let Some(alt) = attr(&card, "img", "alt")?
            {
                let full = alt.trim_start_matches("Bìa ").trim();
                if !full.is_empty() {
                    text = full.into();
                }
            }
            text
        };
        let image = attr(&card, "img", "data-src")?.or(attr(&card, "img", "src")?);
        books.push(book(&path, &title, image.as_deref())?);
    }
    let has_next_page = !books.is_empty() && next(&doc, LIST_NEXT)?.is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    validate(path)?;
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let title = field(&doc, "h1.manga-detail-title")?.ok_or(BAD)?;
    let mut author = None;
    for line in doc.select("p.manga-detail-meta-line")? {
        if field(&line, ".manga-detail-meta-label")?.is_some_and(|s| s.contains("Tác giả")) {
            let names = line
                .select("a.inline-link")?
                .into_iter()
                .map(|a| a.text())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>();
            if !names.is_empty() {
                author = Some(names.join(", "));
            }
            break;
        }
    }
    let genres = doc
        .select(".manga-detail-genre-chips a.chip")?
        .into_iter()
        .map(|n| n.text())
        .filter(|s| !s.is_empty())
        .collect();
    let status = match field(&doc, ".manga-status-pill")?.as_deref() {
        Some("Còn tiếp") => Some("Ongoing".into()),
        Some("Hoàn thành") => Some("Completed".into()),
        Some("Tạm dừng") => Some("On hiatus".into()),
        _ => None,
    };
    let description =
        field(&doc, "[data-description-content]")?.or(field(&doc, ".manga-description__text")?);
    Ok(BookDetails {
        key,
        title,
        author,
        genres,
        status,
        description,
        cover_url: cover(attr(&doc, ".detail-cover img", "src")?.as_deref()),
    })
}

fn next(doc: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(attr(doc, selector, "href")?.filter(|s| s != "#"))
}

fn continuation(book: &str, raw: &str) -> ResultOf<String> {
    // The two sites publish their own pagination parameter. Follow the
    // offered link only on this exact title, never a new path or search.
    let url = utilities::join(book, raw)?;
    let (target, query) = url.split_once('?').ok_or(BAD)?;
    let (field, number) = query.split_once('=').ok_or(BAD)?;
    if target != book
        || field.is_empty()
        || field.len() > 40
        || !field
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        || number != "2"
    {
        return Err(DENIED.into());
    }
    Ok(url)
}

fn chapter_id<'a>(book: &str, route: &'a str) -> ResultOf<&'a str> {
    let (parent, id) = route.trim_end_matches('/').rsplit_once('/').ok_or(BAD)?;
    if parent != "chapters" && parent != format!("{}/chapters", book.trim_end_matches('/')) {
        return Err(DENIED.into());
    }
    if id.is_empty() || id.len() > 160 {
        return Err(BAD.into());
    }
    Ok(id)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    validate(path)?;
    if n != 1 {
        return Err(LIMIT.into());
    }
    let key = format!("{SITE}/{path}");
    let mut doc = document(&key)?;
    let title = field(&doc, "h1.manga-detail-title")?.ok_or(BAD)?;
    let mut rows = vec![];
    let mut dates = vec![];
    let mut routes = serde_json::Map::new();
    // Preserve the provider's three-call budget even on selection. Reverse
    // only a complete list, leaving one request for the chosen chapter.
    for page in 1..=2 {
        let links = doc.select("ul.chapter-list li.chapter a.chapter-link")?;
        if links.is_empty() {
            return Err(BAD.into());
        }
        for link in links {
            if link.select_first(".chapter-lock-icon")?.is_some() {
                continue;
            }
            let raw = link.attr("href").ok_or(BAD)?;
            if raw.contains(['?', '#']) {
                return Err(DENIED.into());
            }
            let route = local_path(&raw)?;
            let id = chapter_id(path, &route)?;
            let label = field(&link, ".chapter-num")?.ok_or(BAD)?;
            let number = label
                .strip_prefix("Chương ")
                .and_then(|s| s.trim().parse().ok());
            let row = chapter(path, id, &label, number)?;
            if routes.insert(id.into(), Value::String(route)).is_some() {
                return Err(BAD.into());
            }
            let date = attr(&link, ".chapter-time", "title")?
                .and_then(|s| day_first(&s.split_once("Cập nhật")?.1.trim().replace('/', ".")))
                .map(|date| format!("{date}T00:00:00+07:00"));
            dates.push(date.unwrap_or_default());
            rows.push(row);
        }
        let Some(raw) = next(&doc, CHAPTER_NEXT)? else {
            break;
        };
        if page == 2 {
            return Err(LIMIT.into());
        }
        doc = document(&continuation(&key, &raw)?)?;
    }
    if rows.is_empty() {
        return Err(DENIED.into());
    }
    upload_dates(&mut rows, &dates);
    rows.reverse();
    Ok(Index {
        page: ChapterPage {
            chapters: rows,
            has_next_page: false,
        },
        publication: Publication {
            current_index: Some(Value::Object(routes)),
            ..Publication::titled(&title)
        },
    })
}

pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let route = selection.index()?[id].as_str().ok_or(DENIED)?;
    let url = format!("{SITE}/{route}");
    let doc = document(&url)?;
    if doc
        .select_first("[data-reader-imgx-access-url]:not([data-reader-imgx-access-url=''])")?
        .is_some()
    {
        return Err(DENIED.into());
    }
    let total = attr(&doc, "[data-reader-lazy-pages]", "data-reader-total-pages")?
        .map(|s| s.parse::<usize>().map_err(|_| BAD))
        .transpose()?;
    let mut pages = vec![];
    let mut seen = BTreeSet::new();
    for img in doc.select("img.page-media:not(noscript img)")? {
        let src = img
            .attr("data-src")
            .filter(|s| !s.trim().is_empty())
            .or_else(|| img.attr("src"))
            .ok_or(BAD)?;
        let raw = src.trim();
        if raw.is_empty()
            || raw.starts_with("data:")
            || raw
                .split('?')
                .next()
                .unwrap_or("")
                .trim_end_matches('/')
                .ends_with("/0.js")
        {
            continue;
        }
        let page = utilities::join(&url, raw)?;
        origin(&page)?;
        if seen.insert(page.clone()) {
            pages.push(page);
        }
        if pages.len() > 512 {
            return Err(LIMIT.into());
        }
    }
    if pages.is_empty() {
        let message = doc.text();
        return Err(if message.contains("Bạn phải bình luận")
            || message.contains("yêu cầu bình luận")
        {
            DENIED
        } else {
            BAD
        }
        .into());
    }
    if total.is_some_and(|n| n != 0 && n != pages.len()) {
        return Err(BAD.into());
    }
    Ok(Images::Direct(pages))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_routes_cannot_be_borrowed_from_a_different_series() {
        assert_eq!(chapter_id("manga/a", "manga/a/chapters/3/").ok(), Some("3"));
        assert_eq!(chapter_id("manga/a", "chapters/3").ok(), Some("3"));
        assert!(chapter_id("manga/a", "manga/b/chapters/3").is_err());
        assert!(chapter_id("manga/a", "manage/3").is_err());
        assert!(validate("manga/a/another").is_err());
        assert!(validate("manga/").is_err());
    }
}
