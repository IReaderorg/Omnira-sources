// Adapted from IReader-extensions, sources/en/(English novel sources).
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
pub use omnira_template_simple_html::factory::novel::reader_selector;
use omnira_template_simple_html::factory::novel::with_title;

/// Filter at document scope before taking detached paragraph fragments.
/// Inputs are fixed lists of simple selectors from the individual sites.
pub fn visible_nodes(css: &str) -> String {
    css.split(',').map(|s| format!(
        "{}:not([hidden]):not([hidden] *):not([aria-hidden=true]):not([aria-hidden=true] *)",
        s.trim()
    )).collect::<Vec<_>>().join(", ")
}

pub fn reader_gate(doc: &Node) -> Result<(), String> {
    if doc
        .select_first("#challenge-form, #cf-challenge-running")?
        .is_some()
    {
        return Err("source.verification".into());
    }
    if doc.select_first(".post-password-form")?.is_some() {
        // Match the established chapter_paragraphs denial for WordPress.
        return Err(PAID.into());
    }
    Ok(())
}

pub fn texts(doc: &Node, css: &str) -> Result<Vec<String>, String> {
    Ok(doc
        .select(css)?
        .into_iter()
        .filter_map(|n| clean(&n.text()))
        .collect())
}

pub fn plain(html: &str) -> Result<Option<String>, String> {
    if html.trim().is_empty() {
        return Ok(None);
    }
    Ok(clean(&Node::parse(html)?.text()))
}

pub fn attr(doc: &Node, selector: &str, name: &str) -> Result<Option<String>, String> {
    Ok(doc
        .select_first(selector)?
        .and_then(|el| el.attr(name))
        .and_then(|s| clean(&s)))
}

pub fn rows(
    html: &str,
    css: &str,
    columns: &[(&str, &str)],
    limit: u32,
) -> Result<Vec<Vec<Option<String>>>, String> {
    if HTML_ROWS.supported() {
        return utilities::html_rows(html, css, columns, limit);
    }
    let doc = Node::parse(html)?;
    let elements = doc.select(css)?;
    if elements.len() > limit as usize {
        return Err(LIMIT.into());
    }
    elements
        .into_iter()
        .map(|row| {
            columns
                .iter()
                .map(|&(selector, name)| {
                    let item = if selector.is_empty() {
                        None
                    } else {
                        row.select_first(selector)?
                    };
                    if !selector.is_empty() && item.is_none() {
                        return Ok(None);
                    }
                    let node = item.as_ref().unwrap_or(&row);
                    Ok(if name.is_empty() {
                        clean(&node.text())
                    } else {
                        node.attr(name)
                    })
                })
                .collect()
        })
        .collect()
}

pub fn cell(row: &[Option<String>], index: usize) -> &str {
    row.get(index)
        .and_then(Option::as_deref)
        .unwrap_or_default()
        .trim()
}

/// Link, title and optional cover selectors are relative to one result card.
/// Empty selectors address the card itself, as in the host row operation.
pub fn cards(
    def: &Definition<'_>,
    html: &str,
    url: &str,
    selector: &str,
    link: &str,
    title: &str,
    image: Option<(&str, &str)>,
) -> Result<Vec<BookItem>, String> {
    let mut fields = vec![(link, "href"), (title, "")];
    if let Some((selector, attribute)) = image {
        // Use the same lazy-image priority as the details reader. Custom
        // attributes retain their original semantics.
        if matches!(attribute, "src" | "data-src") {
            fields.extend(
                ["data-src", "data-lazy-src", "data-original", "src"].map(|name| (selector, name)),
            );
        } else {
            fields.push((selector, attribute));
        }
    }
    let mut records = Vec::new();
    for row in rows(html, selector, &fields, 1024)? {
        let href = cell(&row, 0);
        let Some(title) = clean(cell(&row, 1)) else {
            continue;
        };
        if href.is_empty() || href.starts_with('#') {
            continue;
        }
        let Some(key) = def.link(url, href, Use::Page).ok() else {
            continue;
        };
        let cover_url = row
            .iter()
            .skip(2)
            .flatten()
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
            .find_map(|value| def.link(url, value, Use::Cover).ok());
        records.push(BookItem {
            key,
            title,
            author: None,
            cover_url,
        });
    }
    Ok(records)
}

/// A shared two-column novel detail layout with labelled facts.
pub fn labeled_details(def: &Definition<'_>, key: &str, doc: &Node) -> Result<BookDetails, String> {
    let mut details = BookDetails {
        key: key.into(),
        title: text(doc, "h1")?.ok_or(INVALID)?,
        cover_url: cover(def, doc, key, ".novel-cover a > img")?,
        genres: Vec::new(),
        description: None,
        author: None,
        status: None,
    };
    for row in doc.select(".novel-detail-item")? {
        let Some(label) = text(&row, "h6")? else {
            continue;
        };
        let Some(value) = row.select_first(".novel-detail-body")? else {
            continue;
        };
        match label
            .trim_end_matches(':')
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "description" => details.description = clean(&value.text()),
            "genre" | "genres" => details.genres = texts(&value, "li")?,
            "author" | "authors" | "author(s)" => {
                details.author =
                    clean(&texts(&value, "li")?.join(", ")).or_else(|| clean(&value.text()));
            }
            "status" => details.status = status(&value.text()),
            _ => {}
        }
    }
    Ok(details)
}

pub fn links(
    origin: &str,
    html: &str,
    css: &str,
    prefer_title: bool,
) -> Result<Vec<ChapterItem>, String> {
    links_with_fallback(origin, html, css, prefer_title, "")
}

/// Some sources supply chapter links before the caption is available.
/// A default label is opt-in and never substitutes for a missing URL.
pub fn links_with_fallback(
    origin: &str,
    html: &str,
    css: &str,
    prefer_title: bool,
    fallback: &str,
) -> Result<Vec<ChapterItem>, String> {
    let mut list = Vec::new();
    for row in rows(html, css, &[("", "href"), ("", ""), ("", "title")], 10000)? {
        let href = cell(&row, 0);
        let mut title = cell(&row, 1);
        if (prefer_title || title.is_empty()) && !cell(&row, 2).is_empty() {
            title = cell(&row, 2);
        }
        if title.is_empty() {
            title = fallback;
        }
        if href.is_empty() || title.is_empty() || href.starts_with('#') {
            continue;
        }
        list.push(chapter(public_key(origin, href)?, title.into()));
    }
    Ok(list)
}

pub fn prose(html: &str, key: &str, origin: &str, skip: &str) -> Result<Vec<Part>, String> {
    if html.trim().is_empty() {
        return Err(UNAVAILABLE.into());
    }
    if CHAPTER_HTML.supported() {
        return utilities::chapter(html, key, skip, &[origin]);
    }
    let doc = Node::parse(html)?;
    if doc
        .select_first("script, style, form, iframe, img, [hidden]")?
        .is_some()
        || !skip.is_empty() && doc.select_first(skip)?.is_some()
    {
        return Err(UNSUPPORTED.into());
    }
    let mut sections = texts(&doc, "h1, h2, h3, p, li")?;
    if sections.is_empty() {
        sections = doc.text().lines().filter_map(clean).collect();
    }
    paragraphs(sections)
}

pub fn paragraphs(lines: impl IntoIterator<Item = String>) -> Result<Vec<Part>, String> {
    let mut size = 0;
    let mut parts = Vec::new();
    for text in lines {
        if text.trim().is_empty() {
            continue;
        }
        size += text.len();
        if parts.len() >= 8192 || size > 2 * 1024 * 1024 {
            return Err(LIMIT.into());
        }
        parts.push(Part::Text { text });
    }
    if parts.is_empty() {
        return Err(UNAVAILABLE.into());
    }
    Ok(parts)
}

/// These profiles select individual paragraphs. Keep inline markup for
/// the host projection and never promote a locked page's heading to prose.
pub fn chapter_paragraphs(
    doc: &Node,
    key: &str,
    origin: &str,
    selector: &str,
    title: Option<String>,
) -> Result<Vec<Part>, String> {
    if doc
        .select_first(".chapter-locked, .chapter-protected, .post-password-form, .paywall")?
        .is_some()
    {
        return Err(PAID.into());
    }
    let mut html = String::new();
    for paragraph in doc.select(&reader_selector(selector))? {
        let fragment = paragraph.outer_html();
        if html.len() + fragment.len() > 2 * 1024 * 1024 {
            return Err(LIMIT.into());
        }
        html.push_str(&fragment);
    }
    with_title(prose(&html, key, origin, "[aria-busy=true]")?, title)
}

pub fn article(
    html: &str,
    key: &str,
    origin: &str,
    selector: &str,
    skip: &str,
) -> Result<Vec<Part>, String> {
    titled_article(html, key, origin, selector, skip, "")
}

pub fn titled_article(
    html: &str,
    key: &str,
    origin: &str,
    selector: &str,
    skip: &str,
    heading: &str,
) -> Result<Vec<Part>, String> {
    let doc = Node::parse(html)?;
    if doc
        .select_first(".chapter-locked, .locked-chapter, .chapter-protected, .post-password-form, .paywall, .chapter-paywall")?
        .is_some()
    {
        return Err(PAID.into());
    }
    let root = doc
        .select_first(&reader_selector(selector))?
        .ok_or(UNAVAILABLE)?;
    let skip = if skip.is_empty() {
        "[aria-busy=true]".to_owned()
    } else {
        format!("[aria-busy=true], {skip}")
    };
    let pages = prose(&root.outer_html(), key, origin, &skip)?;
    let title = if heading.is_empty() {
        None
    } else {
        text(&doc, &reader_selector(heading))?
    };
    with_title(pages, title)
}
