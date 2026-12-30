// SPDX-License-Identifier: Apache-2.0
//! Keiyoushi src/ja/ohtawebcomic. The public list owns the exact work URL,
//! including any trailing slash. A catalog key cannot supply a reader URL.
use crate::{SITE, plain, reader::*};
use std::collections::BTreeMap;

const YONDEMILL: &str = "https://www.yondemill.jp";

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.ends_with('/') || path.contains("/episode/") || local_path(&format!("/{path}"))? != path
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn entries() -> ResultOf<Vec<(String, BookItem)>> {
    let doc = document(&format!("{SITE}/list/"))?;
    let mut entries = vec![];
    let mut seen = BTreeMap::new();
    for link in doc.select(".bnrList ul li a")? {
        let path = href(&link)?;
        let key = path.trim_end_matches('/');
        validate(key)?;
        let item = book(
            key,
            &field(&link, ".title")?.ok_or(BAD)?,
            attr(&link, ".pic img", "src")?.as_deref(),
        )?;
        if let Some(old) = seen.insert(key.to_owned(), path.clone()) {
            if old != path {
                return Err(BAD.into());
            }
            continue;
        }
        entries.push((path, item));
    }
    if entries.is_empty() {
        return Err(BAD.into());
    }
    Ok(entries)
}

pub fn catalog(_: &str, query: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if page == 1 {
        let query = query.to_lowercase();
        for (_, item) in entries()? {
            if item.title.to_lowercase().contains(&query) {
                books.push(item);
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn load(path: &str) -> ResultOf<(Node, String)> {
    let (route, _) = entries()?
        .into_iter()
        .find(|(url, _)| url.trim_end_matches('/') == path)
        .ok_or("source.removed")?;
    let doc = document(&format!("{SITE}/{route}"))?;
    let title = field(&doc, "[itemprop=name]")?.ok_or(BAD)?;
    Ok((doc, title))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (doc, title) = load(path)?;
    let style = attr(&doc, ".contentHeader", "style")?;
    let background = style
        .as_deref()
        .and_then(|s| s.split_once("background-image:url("))
        .and_then(|(_, v)| v.split_once(')'))
        .map(|(url, _)| url.trim().trim_matches(['\'', '"']));
    let description = doc
        .select("h3.titleBoader + dl ~ p")?
        .iter()
        .map(Node::text)
        .collect::<Vec<_>>()
        .join("\n");
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        author: field(&doc, "[itemprop=author]")?,
        cover_url: cover(background),
        description: (!description.is_empty()).then_some(description),
        genres: vec![],
        status: None,
    })
}

fn book_id(link: &Node) -> ResultOf<String> {
    let js = link.attr("onclick").ok_or(BAD)?;
    let call = js.trim().trim_end_matches(';').trim();
    let call = call.strip_prefix("return ").unwrap_or(call);
    let raw = call
        .strip_prefix("openBook('")
        .and_then(|s| s.strip_suffix("')"))
        .ok_or(DENIED)?;
    if raw.is_empty()
        || raw.len() > 128
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(DENIED.into());
    }
    Ok(raw.into())
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let (doc, title) = load(path)?;
    let mut issues = vec![];
    for link in doc.select(".backnumberList a[onclick*='openBook']")? {
        let label = field(&link, "dt.number")?.ok_or(BAD)?;
        let n = label
            .split_whitespace()
            .next()
            .ok_or(BAD)?
            .parse::<u32>()
            .map_err(|_| BAD)?;
        let name = field(&link, "div.title")?.ok_or(BAD)?;
        issues.push((n, chapter(path, &book_id(&link)?, &name, Some(n as f32))?));
    }
    issues.sort_by_key(|(n, _)| *n);
    page.chapters = issues.into_iter().map(|(_, issue)| issue).collect();
    if page.chapters.is_empty() {
        for link in doc
            .select(".headBtnList a[onclick*='openBook']")?
            .into_iter()
            .rev()
        {
            page.chapters
                .push(chapter(path, &book_id(&link)?, &link.text(), None)?);
        }
    }
    if page.chapters.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Index {
        page,
        publication: Publication::titled(&title),
    })
}

pub fn images(_: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let landing = format!("{YONDEMILL}/contents/{id}?view=1&u0=1");
    let doc = document(&landing)?;
    let mut reader = None;
    for script in doc.select("script:not([src])")? {
        let body = script.text();
        let Some(address) = body
            .trim()
            .strip_prefix("location.href='")
            .and_then(|s| s.strip_suffix("';"))
        else {
            continue;
        };
        if origin(address)? != YONDEMILL
            || address.contains(['\'', '"'])
            || reader.replace(address.to_owned()).is_some()
        {
            return Err(DENIED.into());
        }
    }
    let viewer = reader.ok_or(DENIED)?;
    plain::pages(&viewer, &document(&viewer)?)
}
