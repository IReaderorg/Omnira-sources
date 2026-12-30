// SPDX-License-Identifier: Apache-2.0
use crate::{SITE, reader::*};

const DIRECTORY: &str = "2013/04/daftar-baca-komik_20.html";

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    let mut pieces = path.split('/');
    let year = decimal(pieces.next().ok_or(DENIED)?)?;
    let month = decimal(pieces.next().ok_or(DENIED)?)?;
    let slug = pieces
        .next()
        .and_then(|s| s.strip_suffix(".html"))
        .ok_or(DENIED)?;
    if pieces.next().is_some()
        || year.len() != 4
        || month.len() != 2
        || slug.is_empty()
        || !slug
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn post(link: &Node) -> ResultOf<String> {
    let href = link.attr("href").ok_or(BAD)?;
    let path = local_path(
        href.strip_prefix("http://mangalay.blogspot.com/")
            .unwrap_or(&href),
    )?;
    validate(&path)?;
    Ok(path)
}

fn directory() -> ResultOf<Vec<BookItem>> {
    let doc = document(&format!("{SITE}/{DIRECTORY}"))?;
    let mut books = vec![];
    for table in doc.select(".post-body table")? {
        let Some(link) = table.select_first("a[href]")? else {
            continue;
        };
        let Some(title) = field(&table, ".tr-caption")? else {
            continue;
        };
        let path = post(&link)?;
        let src = attr(&table, "img", "src")?;
        books.push(book(&path, &title, src.as_deref())?);
    }
    Ok(books)
}

pub fn catalog(_: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n == 1 {
        let query = q.to_lowercase();
        books = directory()?
            .into_iter()
            .filter(|b| b.key == q || b.title.to_lowercase().contains(&query))
            .collect();
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let url = format!("{SITE}/{path}");
    let item = directory()?
        .into_iter()
        .find(|b| b.key == url)
        .ok_or(DENIED)?;
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author: None,
        description: None,
        status: None,
        genres: vec![],
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for a in doc.select(".post-body span > a[href]")? {
            let Some(label) = field(&a, "b")? else {
                continue;
            };
            let id = post(&a)?;
            let number = label.split_whitespace().find_map(|s| s.parse().ok());
            chapters.push(chapter(path, &id, &label, number)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    validate(id)?;
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut nodes = doc.select(".separator img")?;
    // Mangalay appends a navigation graphic to each chapter.
    nodes.pop();
    if nodes.is_empty() {
        return Err(BAD.into());
    }
    let mut urls = vec![];
    for node in nodes {
        let src = node.attr("src").ok_or(BAD)?;
        let src = src.trim();
        let url = if let Some(path) = src.strip_prefix("http://") {
            image(SITE, &format!("https://{path}"))?
        } else {
            image(SITE, src)?
        };
        urls.push(url);
    }
    Ok(Images::Direct(urls))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_blogger_posts() {
        assert!(validate("2013/04/star-1.html").is_ok());
        for bad in [
            "2013/04/../../star.html",
            "2013/04/star.html?x",
            "2013/04/%2e.html",
            "2013/04/.html",
        ] {
            assert!(validate(bad).is_err());
        }
    }
}
