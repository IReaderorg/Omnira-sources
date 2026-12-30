// Adapted from IReader-extensions, sources/multisrc/readnovelfull.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::{INVALID, LIMIT, non_blank};
use omnira_source_sdk::{
    capabilities::CHAPTER_HTML,
    host::{html::Node, utilities},
    protocol::{ChapterItem, ChapterPage, ChapterPageContent as Part, HostHttpResponse},
};
use omnira_template_simple_html::factory::{Definition, Site, Use, novel};
use std::collections::BTreeSet;

/// The archive endpoint returns bare anchors or options. Ordinary book pages
/// may contain advertisements and navigation, so only read their catalog.
pub fn chapter_links(
    site: &impl Site,
    def: &Definition<'_>,
    key: &str,
    response: &HostHttpResponse,
    archive: bool,
) -> Result<ChapterPage, String> {
    let rules = def.chapters.as_ref().ok_or(INVALID)?;
    let doc = Node::parse(&response.body)?;
    if doc
        .select_first(
            "#list-chapter .pagination a, .list-chapter .pagination a, #idData .pagination a",
        )?
        .is_some()
    {
        return Err("page.incomplete".into());
    }
    let selector = if archive {
        "a[href], option[value]"
    } else {
        rules.rows.row
    };
    let links = doc.select(selector)?;
    if links.len() > 4096 {
        return Err(LIMIT.into());
    }
    let mut chapters = Vec::new();
    let mut seen = BTreeSet::new();
    let mut bytes = 0;
    for link in links {
        let href = link.attr("href").and_then(non_blank).or_else(|| {
            if archive {
                link.attr("value").and_then(non_blank)
            } else {
                None
            }
        });
        let Some(href) = href else { continue };
        if href.starts_with('#') {
            continue;
        }
        let nested = match rules.rows.title {
            Some(css) if !archive => link.select_first(css)?.and_then(|n| non_blank(n.text())),
            _ => None,
        };
        // As in ReadNovelFullScraper, a blank option is not a chapter.
        // Leave its key available for a later, labelled copy of the link.
        let Some(title) = nested
            .or_else(|| link.attr("title").and_then(non_blank))
            .or_else(|| non_blank(link.text()))
        else {
            continue;
        };
        let url = def.link(key, &href, Use::Page)?;
        if url == key || !seen.insert(url.clone()) {
            continue;
        }
        bytes += url.len() + title.len();
        if bytes > 1024 * 1024 || title.len() > 2048 {
            return Err(LIMIT.into());
        }
        chapters.push(ChapterItem {
            key: url,
            title,
            number: None,
            date_upload: None,
        });
    }
    if chapters.is_empty() && !archive {
        return Err(INVALID.into());
    }
    site.order(rules.order).apply(&mut chapters);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn prose(
    def: &Definition<'_>,
    key: &str,
    response: &HostHttpResponse,
) -> Result<Vec<Part>, String> {
    let selector = def.content.as_ref().ok_or(INVALID)?.selector;
    let doc = public_reader(&response.body)?;
    let title = doc
        .select_first(&novel::reader_selector(".chr-title, .chapter-title, h2"))?
        .and_then(|n| non_blank(n.text()));
    let fragment = novel::section_html(&doc, &novel::reader_selector(selector))?;
    if title.as_ref().is_some_and(|s| s.len() > 2048) {
        return Err(LIMIT.into());
    }
    let pages = project(def, key, &fragment)?;
    if pages.is_empty() {
        return Err(INVALID.into());
    }
    novel::with_title(pages, title)
}

// ChapterReader.chapterParagraphs uses the first ready reader, without the
// generic scraper's page heading or a second copy rendered for another layout.
pub fn reader(
    def: &Definition<'_>,
    key: &str,
    html: &str,
    selector: &str,
) -> Result<Vec<Part>, String> {
    let doc = public_reader(html)?;
    // Responsive layouts can leave an empty shell before the actual reader.
    // Propagate projection errors and never concatenate duplicate layouts.
    for root in doc
        .select(&novel::reader_selector(selector))?
        .into_iter()
        .take(8)
    {
        let pages = project(def, key, &root.outer_html())?;
        if !pages.is_empty() {
            return Ok(pages);
        }
    }
    Err(INVALID.into())
}

fn public_reader(html: &str) -> Result<Node, String> {
    let doc = Node::parse(html)?;
    if doc
        .select_first(concat!(
            ".chapter-locked, .locked-chapter, .chapter-protected, ",
            ".post-password-form, .paywall, .chapter-paywall"
        ))?
        .is_some()
    {
        return Err("source.subscription".into());
    }
    Ok(doc)
}

fn project(def: &Definition<'_>, key: &str, fragment: &str) -> Result<Vec<Part>, String> {
    let parts = if CHAPTER_HTML.supported() {
        let origin = def.manifest.base_urls.first().ok_or(INVALID)?;
        utilities::chapter(
            fragment,
            key,
            ".ads, .adsbygoogle, .advertisement, .chr-nav, .chapter-nav, [aria-busy=true]",
            &[origin.as_str()],
        )?
    } else {
        plain_text(fragment)?
    };
    if matches!(parts.as_slice(), [Part::Text { text }]
        if text.trim().trim_end_matches(['.', '…']).eq_ignore_ascii_case("loading"))
    {
        return Ok(Vec::new());
    }
    Ok(parts)
}

// Older ABI 1 hosts have DOM operations. Avoid flattening images or hidden
// markup into a fabricated text-only result when the richer helper is absent.
fn plain_text(html: &str) -> Result<Vec<Part>, String> {
    let root = Node::parse(html)?;
    if root
        .select_first(
            "img, script, style, noscript, template, iframe, [hidden], [aria-busy=true], .ads, .adsbygoogle, .advertisement, .chr-nav, .chapter-nav",
        )?
        .is_some()
    {
        return Err("source.unsupported".into());
    }
    let paragraphs = root.select("p")?;
    let mut parts = Vec::new();
    if paragraphs.is_empty() {
        // The DOM serializer normalizes bare break tags to <br>.
        for (i, fragment) in html.split("<br>").enumerate() {
            if i >= 2048 {
                return Err(LIMIT.into());
            }
            if let Some(text) = non_blank(Node::parse(fragment)?.text()) {
                parts.push(Part::Text { text });
            }
        }
    } else {
        if paragraphs.len() > 2048 {
            return Err(LIMIT.into());
        }
        for paragraph in paragraphs {
            if let Some(text) = non_blank(paragraph.text()) {
                parts.push(Part::Text { text });
            }
        }
    }
    Ok(parts)
}
