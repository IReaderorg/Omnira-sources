//! Keiyoushi FastScan, TruyenQQ and TruyenGGVN (Apache-2.0).
//! Each provider owns the URL parameters, labels, and the exact selectors
//! for its grid, information panel and reader.
use super::{LAYOUT, facts, listing, validate};
use crate::{SITE, reader::*};

pub struct Layout {
    pub cards: &'static str,
    pub link: &'static str,
    pub name: Option<&'static str>,
    pub cover: &'static str,
    pub thumbnail: &'static [&'static str],
    pub heading: &'static str,
    pub poster: &'static str,
    pub tags: &'static str,
    pub chapter: &'static str,
    pub images: &'static str,
    pub fields: &'static [&'static str],
    pub unique: bool,
    pub numbered_pager: bool,
}

fn src(node: &Node, fields: &[&str]) -> Option<String> {
    fields.iter().find_map(|key| {
        node.attr(key)
            .filter(|s| !s.is_empty() && !s.starts_with("data:"))
    })
}

fn thumb(doc: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(doc
        .select_first(selector)?
        .as_ref()
        .and_then(|img| src(img, LAYOUT.thumbnail)))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let path = super::direct(&local_path(q)?)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let doc = document(&listing(mode, q, n, filters)?)?;
    let mut books = vec![];
    for card in doc.select(LAYOUT.cards)? {
        let Some(link) = card.select_first(LAYOUT.link)? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = if let Some(selector) = LAYOUT.name {
            field(&card, selector)?.ok_or(BAD)?
        } else {
            link.text()
        };
        books.push(book(&path, &title, thumb(&card, LAYOUT.cover)?.as_deref())?);
    }
    let more = if LAYOUT.numbered_pager {
        doc.select_first(".page_redirect > a:nth-last-child(2) > p:not(.active)")?
            .is_some()
    } else {
        doc.select(".page_redirect a")?
            .iter()
            .any(|a| a.text().contains('›'))
    };
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let (author, state) = facts(&doc)?;
    let status = state.map(|s| {
        let lower = s.to_lowercase();
        if ["đang cập nhật", "đang tiến hành", "đang ra"]
            .iter()
            .any(|p| lower.contains(p))
        {
            "Ongoing".into()
        } else if lower.contains("hoàn thành") {
            "Completed".into()
        } else if lower.contains("tạm ngưng") || lower.contains("tạm hoãn") {
            "On hiatus".into()
        } else {
            s
        }
    });
    let mut lines = vec![];
    for container in doc.select(".story-detail-info")? {
        let blocks = container.select("p")?;
        if blocks.is_empty() {
            lines.push(container.text());
        } else {
            lines.extend(blocks.iter().map(Node::text));
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, LAYOUT.heading)?.ok_or(BAD)?,
        author,
        status,
        genres: doc.select(LAYOUT.tags)?.iter().map(Node::text).collect(),
        cover_url: cover(thumb(&doc, LAYOUT.poster)?.as_deref()),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for link in doc.select(LAYOUT.chapter)? {
            let id = href(&link)?;
            chapters.push(chapter(path, &id, &link.text(), None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut seen = std::collections::BTreeSet::new();
    let mut urls = vec![];
    for img in doc.select(LAYOUT.images)? {
        let Some(raw) = src(&img, LAYOUT.fields) else {
            continue;
        };
        let url = image(SITE, &raw)?;
        if !LAYOUT.unique || seen.insert(url.clone()) {
            urls.push(url);
        }
    }
    Ok(Images::Direct(urls))
}
