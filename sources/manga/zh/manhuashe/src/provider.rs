use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "comic_")
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| q.strip_prefix("https://www.m206.com/"))
    {
        let path = local_path(raw)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let url = match mode {
        "latest" => format!("{SITE}/category/order/addtime/page/{n}"),
        "search" if !q.is_empty() => format!("{SITE}/search/{}/{n}", encode_query_component(q)),
        _ => format!("{SITE}/category/order/hits/page/{n}"),
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("div.comic-list > div.comic-item")? {
        let path = href(&card.select_first("a")?.ok_or(BAD)?)?;
        validate(&path)?;
        let title = field(&card, "h3 a")?.ok_or(BAD)?;
        books.push(book(&path, &title, attr(&card, "img", "src")?.as_deref())?);
    }
    let current = attr(&doc, "div.pagination > a.on", "href")?;
    let next = attr(&doc, "div.pagination > a.next", "href")?;
    Ok(BookPage {
        books,
        has_next_page: next.is_some() && next != current,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let tags = doc.select("div.comic-meta-info > div.comic-tags > span")?;
    let genres = tags
        .first()
        .map(Node::text)
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let status = tags
        .last()
        .map(Node::text)
        .filter(|s| matches!(s.as_str(), "连载" | "连载中" | "完结" | "已完结"));
    let author = doc
        .select("div.comic-stats > div.stat-item")?
        .iter()
        .find_map(|row| {
            row.text()
                .strip_prefix("作者：")
                .map(|s| s.trim().to_owned())
        });
    Ok(BookDetails {
        key,
        title: field(&doc, "div.comic-meta-info > h1")?.ok_or(BAD)?,
        author,
        status,
        genres,
        cover_url: cover(attr(&doc, "div.comic-cover-large > img", "src")?.as_deref()),
        description: field(&doc, "div.comic-description > p")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for a in doc
            .select("#chapter-list > div.chapter-item > a")?
            .iter()
            .rev()
        {
            chapters.push(chapter(path, &href(a)?, &a.text(), None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "div.comic-content > img", &["src"], false)
}
