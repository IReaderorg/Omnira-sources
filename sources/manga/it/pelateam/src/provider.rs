//! PelaTeam.kt. The original guest stores the whole relative URL, query included.
//! Compare decoded series names, but never rewrite saved work or chapter keys.
use crate::{SITE, reader::*, shared::*};
use std::collections::{BTreeMap, BTreeSet};
inputs!(public, page, shown, at, select, detail_line, public_link);

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn series(path: &str) -> ResultOf<String> {
    if !path.starts_with("Computer/") || path.len() > 500 || path.contains("/episode/") {
        return Err(DENIED.into());
    }
    local_path(&format!("{SITE}/{path}"))?;
    let mut series = None;
    let mut fields = BTreeSet::new();
    for pair in path.split_once('?').ok_or(DENIED)?.1.split('&') {
        let (label, raw) = pair.split_once('=').ok_or(DENIED)?;
        if !fields.insert(label) {
            return Err(DENIED.into());
        }
        let value = decode_query_value(raw)?;
        if value.trim().is_empty()
            || value.contains(['#', '%', '/', '\\', '&', '?', '='])
            || value.starts_with('.')
        {
            return Err(DENIED.into());
        }
        match label {
            "manga" => series = Some(value.into_owned()),
            "cap" | "capitolo" | "chapter" | "id" | "page"
                if value
                    .chars()
                    .all(|c| c.is_alphanumeric() || "._-".contains(c)) => {}
            _ => return Err(DENIED.into()),
        }
    }
    series.ok_or_else(|| DENIED.into())
}

pub fn validate(path: &str) -> ResultOf<()> {
    if !path.starts_with("Computer/?manga=") || path.contains('&') {
        return Err(DENIED.into());
    }
    series(path).map(|_| ())
}

fn link(base: &str, raw: &str) -> ResultOf<String> {
    let url = at(base, raw)?;
    Ok(url
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?
        .into())
}
fn card(row: &Node) -> ResultOf<BookItem> {
    let base = format!("{SITE}/Computer/");
    let path = link(&base, &need(row, ".nomeserie a@href")?)?;
    validate(&path)?;
    let art = row.select_first("a.thumb img")?.and_then(|img| {
        ["data-src", "src"].into_iter().find_map(|key| {
            let raw = img.attr(key)?;
            let url = at(&base, raw.trim()).ok()?;
            cover(Some(&url))
        })
    });
    book(&path, &need(row, ".nomeserie a")?, art.as_deref())
}
pub fn catalog(_: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if n != 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let base = format!("{SITE}/Computer/");
    if q.contains("://") {
        // A pasted public alias can identify the work. Only SITE may be fetched.
        let path = public_link(q, &["www.pelateam.org"])?;
        series(path)?;
        let raw = path
            .split_once('?')
            .ok_or(DENIED)?
            .1
            .split('&')
            .find_map(|v| v.strip_prefix("manga="))
            .ok_or(DENIED)?;
        return Ok(one_book(details(&format!("Computer/?manga={raw}"))?));
    }
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    let query = q.trim().to_lowercase();
    for row in page(&base)?.select("div.listed")? {
        let item = card(&row)?;
        if item.title.to_lowercase().contains(&query) && seen.insert(item.key.clone()) {
            books.push(item)
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn load(path: &str) -> ResultOf<(Node, Node, BookItem)> {
    validate(path)?;
    let doc = page(&format!("{SITE}/{path}"))?;
    let row = doc.select_first("div.listed2")?.ok_or(DENIED)?;
    let item = card(&row)?;
    if series(&item.key[SITE.len() + 1..])? != series(path)? {
        return Err(DENIED.into());
    }
    Ok((doc, row, item))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (_doc, row, item) = load(path)?;
    let mut description = None;
    let mut author = None;
    let mut artist = None;
    let mut status = None;
    for block in row.select(".riqtesto")? {
        if block.select_first("b")?.is_none() {
            description = Some(block.text().trim().to_string());
            continue;
        }
        let text = block.text();
        for (label, tail) in ["Storia:", "Disegni:", "Stato:"]
            .iter()
            .filter_map(|label| text.split_once(*label).map(|(_, rest)| (*label, rest)))
        {
            let mut value = tail;
            for next in ["Storia:", "Disegni:", "Stato:"] {
                if let Some((head, _)) = value.split_once(next) {
                    value = head
                }
            }
            match (label, value.trim()) {
                (_, "") => {}
                ("Storia:", v) => author = Some(v.to_string()),
                ("Disegni:", v) => artist = Some(v.to_string()),
                ("Stato:", "In corso") => status = Some("Ongoing".into()),
                ("Stato:", "Concluso") => status = Some("Completed".into()),
                _ => {}
            }
        }
    }
    if let Some(v) = artist {
        detail_line(&mut description, "Disegni", &v)
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: item.title,
        cover_url: item.cover_url,
        genres: vec![],
        author,
        status,
        description,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let (doc, row, _) = load(path)?;
    let name = series(path)?;
    let mut chapters = vec![];
    for node in doc.select("a[title='Capitolo Italiano']")? {
        if !shown(&node)? {
            continue;
        }
        let id = link(&format!("{SITE}/{path}"), &node.attr("href").ok_or(BAD)?)?;
        if series(&id)? != name || id == path {
            return Err(DENIED.into());
        }
        let title = need(&node, "b")?;
        let number = title
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .find_map(|s| s.parse().ok());
        chapters.push(chapter(path, &id, &title, number)?)
    }
    if let Some(first) = chapters.first_mut()
        && let Some(label) = field(&row, ".riqcap12 a")?
        && label
            .split_once(':')
            .map_or(label.as_str(), |(_, s)| s)
            .trim()
            == first.title
        && let Some(date) =
            field(&row, ".riqcap12 c1")?.and_then(|s| day_first(&s.replace('/', ".")))
    {
        upload_dates(std::slice::from_mut(first), &[date])
    }
    chapters.reverse();
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    if series(id)? != series(path)? {
        return Err(DENIED.into());
    }
    let url = format!("{SITE}/{id}");
    // Collect the entire selected document before checking continuity. Returning
    // after the first script can truncate a chapter or miss a conflicting page.
    let mut pages = BTreeMap::new();
    for script in page(&url)?.select("script")? {
        for piece in script.outer_html().split("imageArray[").skip(1) {
            let Some((index, tail)) = piece.split_once(']') else {
                continue;
            };
            let Ok(n) = index.parse::<u32>() else {
                continue;
            };
            let Some(value) = tail.trim_start().strip_prefix('=') else {
                continue;
            };
            let literal = value.trim_start();
            let quote = literal
                .chars()
                .next()
                .filter(|c| matches!(c, '\'' | '"'))
                .ok_or(BAD)?;
            let (raw, rest) = literal[1..].split_once(quote).ok_or(BAD)?;
            if !rest.trim().is_empty() && !rest.trim_start().starts_with([';', '<']) {
                return Err(BAD.into());
            }
            if n > 1024 {
                return Err(LIMIT.into());
            }
            if pages.insert(n, at(&url, raw)?).is_some() {
                return Err(BAD.into());
            }
        }
    }
    let first = *pages.keys().next().ok_or(BAD)?;
    let last = *pages.keys().next_back().ok_or(BAD)?;
    if first > 1 || (last - first + 1) as usize != pages.len() {
        return Err(BAD.into());
    }
    direct(pages.into_values().collect())
}
