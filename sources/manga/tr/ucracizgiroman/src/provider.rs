// SPDX-License-Identifier: Apache-2.0
use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;
use std::collections::BTreeSet;

const ARCHIVE: &str = "https://ucracizgiroman.blogspot.com/";
const BLOGGER_IMAGES: &str = "https://blogger.googleusercontent.com";
const PER_PAGE: usize = 24;
const PANELS: &str = "div.post_body div.separator img:not(a[href] img)";
const PDF: &str = "iframe[src*='drive.google.com/file/d/']";

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

/// A Blogger post is /YYYY/MM/slug.html. Never treat a feed permalink
/// or the older blogspot address as the authority for a request.
pub fn validate(path: &str) -> ResultOf<()> {
    let mut parts = path.split('/');
    let year = parts.next().ok_or(DENIED)?;
    let month = parts.next().ok_or(DENIED)?;
    let file = parts.next().ok_or(DENIED)?;
    if year.len() != 4
        || decimal(year).is_err()
        || month.len() != 2
        || !("01"..="12").contains(&month)
        || decimal(month).is_err()
        || !file.ends_with(".html")
        || parts.next().is_some()
        || local_path(&format!("/{path}"))? != path
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn post_path(url: &str) -> ResultOf<String> {
    let path = local_path(url.strip_prefix(ARCHIVE).unwrap_or(url))?;
    validate(&path)?;
    Ok(path)
}

fn artwork(raw: Option<&str>) -> Option<String> {
    let url = image(SITE, raw?.trim()).ok()?;
    if !matches!(origin(&url).ok()?, SITE | BLOGGER_IMAGES) {
        return None;
    }
    // Only the size segment immediately before the filename is replaceable.
    if !url.contains('?')
        && let Some((parent, file)) = url.rsplit_once('/')
        && !file.is_empty()
        && let Some((prefix, size)) = parent.rsplit_once('/')
        && let Some(width) = size.strip_prefix(['w', 's'])
        && width.starts_with(|c: char| c.is_ascii_digit())
        && width
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Some(format!("{prefix}/s0/{file}"));
    }
    Some(url)
}

fn entry(row: &Value) -> Option<BookItem> {
    let path = row["link"].as_array()?.iter().find_map(|link| {
        if link["rel"] != "alternate" {
            return None;
        }
        post_path(link["href"].as_str()?).ok()
    })?;
    let mut result = book(&path, required(&row["title"]["$t"]).ok()?, None).ok()?;
    result.cover_url = artwork(row["media$thumbnail"]["url"].as_str());
    Some(result)
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if q.contains("://") {
        return direct(&post_path(q)?);
    }
    let query = encode(format!("DURUM {q}").trim());
    let by = if mode == "latest" {
        "updated"
    } else {
        "published"
    };
    let start = (n as usize - 1) * PER_PAGE + 1;
    let result = json(&format!(
        "{SITE}/feeds/posts/summary?alt=json&q={query}&orderby={by}&start-index={start}&max-results={}",
        PER_PAGE + 1
    ))?;
    let feed = result["feed"].as_object().ok_or(BAD)?;
    let entries = match feed.get("entry") {
        None => &[][..],
        Some(rows) => array(rows)?,
    };
    let mut seen = BTreeSet::new();
    let books = entries
        .iter()
        .take(PER_PAGE)
        .filter_map(entry)
        .filter(|book| seen.insert(book.key.clone()))
        .collect();
    Ok(BookPage {
        books,
        has_next_page: entries.len() > PER_PAGE,
    })
}

fn direct(path: &str) -> ResultOf<BookPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    for link in doc.select("div.post_body a[href]")? {
        if link.text().trim().eq_ignore_ascii_case("Sayıyı İndir") {
            let parent = post_path(&link.attr("href").ok_or(BAD)?)?;
            if parent != path {
                return Ok(one_book(details(&parent)?));
            }
        }
    }
    if doc.select_first("div.issue")?.is_none() && doc.select_first(PANELS)?.is_none() {
        return Err(UNSUPPORTED.into());
    }
    Ok(one_book(metadata(path, &doc)?))
}

fn metadata(path: &str, doc: &Node) -> ResultOf<BookDetails> {
    let mut status = None;
    let mut description = vec![];
    if let Some(p) = doc.select_first("p#description")? {
        let html = p.outer_html().replace("<br>", "\n");
        let text = Node::parse(&html)?.text();
        for line in text.lines().map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(value) = line.strip_prefix("DURUM:") {
                status = Some(value.trim().to_owned());
            } else {
                description.push(line.to_owned());
            }
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(doc, "h1.post_title")?.ok_or(BAD)?,
        author: None,
        genres: vec![],
        status,
        description: (!description.is_empty()).then(|| description.join("\n")),
        cover_url: artwork(attr(doc, "img#cover", "src")?.as_deref()),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    metadata(path, &document(&format!("{SITE}/{path}"))?)
}

fn panels(doc: &Node) -> ResultOf<Vec<String>> {
    // A Drive viewer requires document rendering. Never parse it as a list
    // of page images or follow its download, confirmation or sign-in links.
    if doc.select_first(PDF)?.is_some() {
        return Err(UNSUPPORTED.into());
    }
    let mut images = vec![];
    for node in doc.select(PANELS)? {
        if images.len() == 1024 {
            return Err(LIMIT.into());
        }
        images.push(image(SITE, node.attr("src").ok_or(BAD)?.trim())?);
    }
    Ok(images)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let doc = document(&format!("{SITE}/{path}"))?;
    let title = field(&doc, "h1.post_title")?.ok_or(BAD)?;
    let mut publication = Publication::titled(&title);
    if doc.select_first("div.issue")?.is_none() {
        let urls = panels(&doc)?;
        if !urls.is_empty() {
            page.chapters.push(chapter(path, path, &title, None)?);
            publication.current_index = Some(Value::from(urls));
        }
    } else {
        let mut seen = BTreeSet::new();
        for issue in doc.select("div.issue li")? {
            let Some(key) = issue.select("a[href]")?.iter().find_map(|a| {
                if !a.text().trim().eq_ignore_ascii_case("Online Oku") {
                    return None;
                }
                post_path(&a.attr("href")?).ok()
            }) else {
                continue;
            };
            if key == path || !seen.insert(key.clone()) {
                continue;
            }
            let name = field(&issue, ".uk-accordion-title")?.ok_or(BAD)?;
            let number = page.chapters.len() as f32 + 1.0;
            page.chapters
                .push(chapter(path, &key, &name, Some(number))?);
        }
        page.chapters.reverse();
    }
    Ok(Index { page, publication })
}

pub fn images(selected: &Selection<'_>, id: &str) -> ResultOf<Images> {
    validate(id)?;
    let urls = if id == &**selected {
        // One-shot chapters already contain the page list in the current
        // membership response. Do not fetch the very same post a second time.
        array(selected.index()?)?
            .iter()
            .map(|v| required(v).map(str::to_string))
            .collect::<ResultOf<Vec<_>>>()?
    } else {
        panels(&document(&format!("{SITE}/{id}"))?)?
    };
    if urls.is_empty() {
        return Err(BAD.into());
    }
    Ok(Images::Direct(urls))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_post_paths_only() -> ResultOf<()> {
        assert_eq!(
            post_path(&format!("{ARCHIVE}2024/03/sky.html?m=1"))?,
            "2024/03/sky.html"
        );
        for raw in [
            "/2024/00/x.html",
            "/2024/13/x.html",
            "/2024/03/x%2fy.html",
            "/2024/03/index",
            "/2024/03/.html",
            "https://other.invalid/2024/03/sky.html",
        ] {
            assert!(post_path(raw).is_err());
        }
        Ok(())
    }

    #[test]
    fn size_segment_only_on_known_art_hosts() {
        assert_eq!(
            artwork(Some("/s72-c/f.png")),
            Some(format!("{SITE}/s0/f.png"))
        );
        assert_eq!(
            artwork(Some("/s72-c/f.png?v=2")),
            Some(format!("{SITE}/s72-c/f.png?v=2"))
        );
        assert_eq!(artwork(Some("https://other.invalid/s72-c/f.png")), None);
    }
}
